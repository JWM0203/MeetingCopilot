// Test-only implementation of the capture ABI. There is no microphone,
// general playback or permission fallback. Only this player's own output
// Core Audio tap or mixer can enter the provider connection.
import Foundation
import AVFoundation
import CoreAudio

// Resolve the running player's process object after it has opened its output.
func fixtureTap(_ uid:String)->CATapDescription? {
    var addr=AudioObjectPropertyAddress(mSelector:kAudioHardwarePropertyTranslatePIDToProcessObject,
        mScope:kAudioObjectPropertyScopeGlobal,mElement:kAudioObjectPropertyElementMain)
    var pid=getpid()
    var id=AudioObjectID(kAudioObjectUnknown)
    var size=UInt32(MemoryLayout.size(ofValue:id))
    guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject),&addr,
        UInt32(MemoryLayout.size(ofValue:pid)),&pid,&size,&id)==noErr,
        id != kAudioObjectUnknown else{return nil}
    let desc = ProcessInfo.processInfo.environment["MC_QA_TAP"]=="mixdown"
        ? CATapDescription(stereoMixdownOfProcesses:[id])
        : CATapDescription(processes:[id],deviceUID:uid,stream:0)
    guard !desc.isExclusive,desc.processes==[id] else{return nil}
    return desc
}

final class Playback {
    let engine = AVAudioEngine()
    let player = AVAudioPlayerNode()
    let lock=NSLock()
    var active=true
    var attached=false
    var wave:AVAudioFile?
    var loopback:SystemInput?
    func begin(_ context:UnsafeMutableRawPointer,_ receive:@escaping AudioSink) throws {
        let url:URL
        if Bundle.main.bundleIdentifier == "com.jwm0203.MeetingCopilotAudioTest" {
            guard let bundled=Bundle.main.url(forResource:"question",withExtension:"aiff") else{throw NSError(domain:"Fixture",code:3)}
            url=bundled
        } else {
            url=URL(fileURLWithPath:FileManager.default.currentDirectoryPath).appendingPathComponent("question.aiff")
        }
        let file=try AVAudioFile(forReading:url)
        wave=file
        engine.attach(player)
        let mixer=engine.mainMixerNode
        engine.connect(player,to:mixer,format:file.processingFormat)
        player.volume=0.12
        let output=mixer.outputFormat(forBus:0)
        guard output.channelCount>0 && output.sampleRate>0 else {throw NSError(domain:"Output",code:1)}
        let mode=ProcessInfo.processInfo.environment["MC_QA_TAP"] ?? "player"
        guard ["device","mixdown","player"].contains(mode) else{throw NSError(domain:"Mode",code:1)}
        let useDevice=mode != "player"
        if !useDevice {
            mixer.installTap(onBus:0,bufferSize:1024,format:output){[weak self] buffer,_ in
                guard let self else{return}
                self.lock.lock();defer{self.lock.unlock()}
                guard self.active else{return}
                guard let data=buffer.floatChannelData?[0],buffer.frameLength>0 else{return}
                receive(context,data,Int(buffer.frameLength),UInt32(buffer.format.sampleRate))
            }
            attached=true
        }
        player.scheduleFile(file,at:nil)
        engine.prepare()
        try engine.start()
        if useDevice {
            let input=SystemInput()
            guard input.open("",context,receive) else{throw NSError(domain:"CoreAudio",code:2)}
            loopback=input
        }
        player.play(at:AVAudioTime(hostTime:mach_absolute_time()+AVAudioTime.hostTime(forSeconds:0.7)))
    }
    func stop(){
        lock.lock();active=false;lock.unlock()
        loopback=nil
        player.stop()
        engine.stop()
        if attached {engine.mainMixerNode.removeTap(onBus:0);attached=false}
    }
}

@_cdecl("mc_system_start")
public func startTest(_ choice:UnsafePointer<CChar>,_ ptr:UnsafeMutableRawPointer,_ callback:@escaping AudioSink)->UnsafeMutableRawPointer?{
    guard String(cString:choice).isEmpty else{return nil}
    let play=Playback()
    do {
        try play.begin(ptr,callback)
        return Unmanaged.passRetained(play).toOpaque()
    }catch{play.stop();return nil}
}

@_cdecl("mc_system_stop")
public func stopTest(_ handle:UnsafeMutableRawPointer){
    let play=Unmanaged<Playback>.fromOpaque(handle).takeRetainedValue()
    play.stop()
}
@_cdecl("mc_mic_allowed")
public func noMic()->Bool{false}
func requestMicrophoneForCheck()->Bool{false}

@_cdecl("mc_fixture_only")
public func fixtureOnly()->Bool{true}
