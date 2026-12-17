import Foundation
import CoreAudio
import AVFoundation

// A private, input-only aggregate. No change to the system's default output.
private func property(_ object:AudioObjectID,_ selector:AudioObjectPropertySelector,
                      _ scope:AudioObjectPropertyScope=kAudioObjectPropertyScopeGlobal)->AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector:selector,mScope:scope,mElement:kAudioObjectPropertyElementMain)
}
private func stringProperty(_ device:AudioObjectID,_ selector:AudioObjectPropertySelector)->String? {
    var addr=property(device,selector)
    var value:Unmanaged<CFString>?
    var size=UInt32(MemoryLayout.size(ofValue:value))
    guard AudioObjectGetPropertyData(device,&addr,0,nil,&size,&value)==noErr else{return nil}
    return value?.takeRetainedValue() as String?
}
// CPAL 0.15 probes formats by enabling a HAL input unit even on its output
// enumeration path. Reading device properties does not need an I/O unit.
private func audioDevices(_ inputs:Bool)->[(AudioObjectID,String)] {
    let system=AudioObjectID(kAudioObjectSystemObject)
    var addr=property(system,kAudioHardwarePropertyDevices)
    var size:UInt32=0
    let stride=MemoryLayout<AudioObjectID>.stride
    guard AudioObjectGetPropertyDataSize(system,&addr,0,nil,&size)==noErr,
          size>0,Int(size)%stride==0 else{return []}
    var ids=[AudioObjectID](repeating:0,count:Int(size)/stride)
    guard AudioObjectGetPropertyData(system,&addr,0,nil,&size,&ids)==noErr else{return []}
    let scope=inputs ? kAudioObjectPropertyScopeInput : kAudioObjectPropertyScopeOutput
    return ids.prefix(Int(size)/stride).compactMap { id in
        var streams=property(id,kAudioDevicePropertyStreams,scope)
        var n:UInt32=0
        guard AudioObjectGetPropertyDataSize(id,&streams,0,nil,&n)==noErr,n>0,
              let name=stringProperty(id,kAudioObjectPropertyName)?.trimmingCharacters(in:.whitespacesAndNewlines),
              !name.isEmpty,name != "MeetingCopilot Internal Tap" else{return nil}
        return (id,name)
    }
}
public typealias DeviceNameSink = @convention(c) (UnsafeMutableRawPointer,UnsafePointer<CChar>)->Void
@_cdecl("mc_device_names")
public func deviceNames(_ inputs:Bool,_ context:UnsafeMutableRawPointer,_ receive:DeviceNameSink) {
    autoreleasepool {
        for (_,name) in audioDevices(inputs) {
            name.withCString {receive(context,$0)}
        }
    }
}
private func outputUID(_ selected:String)->String? {
    let system=AudioObjectID(kAudioObjectSystemObject)
    var output=AudioObjectID(kAudioObjectUnknown)
    if selected.isEmpty {
        var addr=property(system,kAudioHardwarePropertyDefaultOutputDevice)
        var size=UInt32(MemoryLayout.size(ofValue:output))
        guard AudioObjectGetPropertyData(system,&addr,0,nil,&size,&output)==noErr else {return nil}
    } else {
        let candidates=audioDevices(false).filter { $0.1 == selected }
        guard candidates.count==1 else {return nil}
        output=candidates[0].0
    }
    return stringProperty(output,kAudioDevicePropertyDeviceUID)
}
public typealias AudioSink = @convention(c) (UnsafeMutableRawPointer, UnsafePointer<Float>?, Int, UInt32)->Void
final class SystemInput {
    private var tap:AudioObjectID=0
    private var device:AudioObjectID=0
    private var proc:AudioDeviceIOProcID?
    private let queue=DispatchQueue(label:"MeetingCopilot.output",qos:.userInteractive)
    func open(_ choice:String, _ context:UnsafeMutableRawPointer, _ sink:@escaping AudioSink)->Bool {
        guard let uid=outputUID(choice) else {return false}
        #if MC_FIXTURE
        // The integration runner must never see other processes, even on failure.
        guard let desc=fixtureTap(uid) else{return false}
        #else
        let desc=CATapDescription(excludingProcesses:[],deviceUID:uid,stream:0)
        #endif
        desc.name="MeetingCopilot"
        desc.isPrivate=true
        desc.muteBehavior = .unmuted
        guard AudioHardwareCreateProcessTap(desc,&tap)==noErr else{return false}
        let options:[String:Any]=[
            kAudioAggregateDeviceNameKey:"MeetingCopilot Internal Tap",
            kAudioAggregateDeviceUIDKey:UUID().uuidString,
            kAudioAggregateDeviceIsPrivateKey:true,
            kAudioAggregateDeviceIsStackedKey:false,
            kAudioAggregateDeviceTapAutoStartKey:true,
            kAudioAggregateDeviceTapListKey:[[kAudioSubTapUIDKey:desc.uuid.uuidString,kAudioSubTapDriftCompensationKey:true]]
        ]
        guard AudioHardwareCreateAggregateDevice(options as CFDictionary,&device)==noErr else{return false}
        var fmt=AudioStreamBasicDescription()
        var size=UInt32(MemoryLayout.size(ofValue:fmt))
        var address=property(tap,kAudioTapPropertyFormat)
        guard AudioObjectGetPropertyData(tap,&address,0,nil,&size,&fmt)==noErr,
              fmt.mFormatID==kAudioFormatLinearPCM,fmt.mFormatFlags & kAudioFormatFlagIsFloat != 0,
              fmt.mBitsPerChannel==32,(8000...384000).contains(fmt.mSampleRate) else{return false}
        let rate=UInt32(fmt.mSampleRate.rounded())
        let mono=NSMutableData(length:8192*4)!
        // The queue serializes packets. The Rust receiver owns the context
        // until close() has destroyed the IO proc and drained this queue.
        let status=AudioDeviceCreateIOProcIDWithBlock(&proc,device,queue) { _,input,_,_,_ in
            let buffers=UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating:input))
            guard let first=buffers.first,first.mNumberChannels>0 else{return}
            let frames=Int(first.mDataByteSize)/4/Int(first.mNumberChannels)
            guard frames>0 && frames<=8192 else{return}
            let out=mono.mutableBytes.assumingMemoryBound(to:Float.self)
            memset(out,0,frames*4)
            var count=0
            for b in buffers {
                let channels=Int(b.mNumberChannels)
                guard let data=b.mData?.assumingMemoryBound(to:Float.self),channels>0,
                        Int(b.mDataByteSize)>=frames*4*channels else {continue}
                count+=channels
                for i in 0..<frames {
                    for c in 0..<channels {out[i]+=data[i*channels+c]}
                }
            }
            guard count>0 else{return}
            for i in 0..<frames {out[i]/=Float(count)}
            sink(context,out,frames,rate)
        }
        guard status==noErr,let proc else{return false}
        return AudioDeviceStart(device,proc)==noErr
    }
    deinit {
        if let proc {
            AudioDeviceStop(device,proc)
            AudioDeviceDestroyIOProcID(device,proc)
            queue.sync {}
        }
        if device != 0 {AudioHardwareDestroyAggregateDevice(device)}
        if tap != 0 {AudioHardwareDestroyProcessTap(tap)}
    }
}
#if !MC_FIXTURE
@_cdecl("mc_system_start")
public func startSystem(_ choice:UnsafePointer<CChar>, _ context:UnsafeMutableRawPointer,
                        _ sink:@escaping AudioSink)->UnsafeMutableRawPointer? {
    autoreleasepool {
        let tap=SystemInput()
        guard tap.open(String(cString:choice),context,sink) else{return nil}
        return Unmanaged.passRetained(tap).toOpaque()
    }
}
@_cdecl("mc_system_stop")
public func stopSystem(_ handle:UnsafeMutableRawPointer) {
    Unmanaged<SystemInput>.fromOpaque(handle).release()
}
@_cdecl("mc_mic_allowed")
public func micAllowed()->Bool {
    switch AVCaptureDevice.authorizationStatus(for:.audio) {
    case .authorized:return true
    case .notDetermined:
        AVCaptureDevice.requestAccess(for:.audio){_ in}
        return false
    default:return false
    }
}

func requestMicrophoneForCheck()->Bool {
    let deadline=Date().addingTimeInterval(90)
    if micAllowed(){return true}
    while AVCaptureDevice.authorizationStatus(for:.audio) == .notDetermined && Date() < deadline {
        RunLoop.current.run(until:Date().addingTimeInterval(0.1))
    }
    return AVCaptureDevice.authorizationStatus(for:.audio) == .authorized
}
#endif
