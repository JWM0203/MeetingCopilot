import AppKit
import AVFoundation
import OpenGL.GL3

// The source is this app's GL back buffer only. Never request desktop frames.
// Present only through the removable protected layer. The underlying GL
// buffer is cleared before swap, including when the renderer fails.
private final class Overlay: NSView {
    override func hitTest(_ point:NSPoint)->NSView? {nil}
}

final class ProtectedSurface {
    fileprivate let overlay=Overlay()
    let video=AVSampleBufferDisplayLayer()
    private weak var content:NSView?
    private var pool:CVPixelBufferPool?
    private var size=CGSize.zero
    private var pixels:NSMutableData?
    private var failed=false
    func invalidate(){
        failed=true
        overlay.isHidden=true
    }
    var ready:Bool {
        !failed && video.preventsCapture && video.sampleBufferRenderer.status != .failed &&
            !video.isOutputObscuredDueToInsufficientExternalProtection && overlay.superview != nil
    }
    init(_ v:NSView){
        content=v
        video.preventsCapture=true
        video.videoGravity = .resize
        video.preventsDisplaySleepDuringVideoPlayback=false
        overlay.wantsLayer=true
        overlay.autoresizingMask=[.width,.height]
        overlay.layer?.cornerRadius=12
        overlay.layer?.masksToBounds=true
        overlay.layer?.addSublayer(video)
        v.superview?.addSubview(overlay,positioned:.above,relativeTo:v)
        resize()
    }
    deinit {
        video.sampleBufferRenderer.flush()
        overlay.removeFromSuperview()
    }
    func resize(){
        guard let v=content else{return}
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        overlay.frame=v.frame
        video.frame=overlay.bounds
        CATransaction.commit()
    }
    func draw(_ width:Int,_ height:Int)->Bool {
        guard ready, width>0,height>0,width<=16384,height<=16384,width*height<=33554432 else{return false}
        let renderer=video.sampleBufferRenderer
        let next=CGSize(width:width,height:height)
        if size != next {
            resize()
            let attrs:[String:Any]=[
                kCVPixelBufferPixelFormatTypeKey as String:kCVPixelFormatType_32BGRA,
                kCVPixelBufferWidthKey as String:width,kCVPixelBufferHeightKey as String:height,
                kCVPixelBufferIOSurfacePropertiesKey as String:[:]
            ]
            guard CVPixelBufferPoolCreate(nil,nil,attrs as CFDictionary,&pool)==kCVReturnSuccess else {return false}
            pixels=NSMutableData(length:width*height*4)
            size=next
        }
        guard renderer.isReadyForMoreMediaData else {return true}
        var buffer:CVPixelBuffer?
        guard let pool,let pixels,CVPixelBufferPoolCreatePixelBuffer(nil,pool,&buffer)==kCVReturnSuccess,
              let frame=buffer,CVPixelBufferLockBaseAddress(frame,[])==kCVReturnSuccess else{return false}
        let stride=width*4
        let dstStride=CVPixelBufferGetBytesPerRow(frame)
        let dst=CVPixelBufferGetBaseAddress(frame)!
        let raw=pixels.mutableBytes
        glReadPixels(0,0,GLsizei(width),GLsizei(height),GLenum(GL_BGRA),GLenum(GL_UNSIGNED_BYTE),raw)
        for i in 0..<height {memcpy(dst+i*dstStride,raw+(height-1-i)*stride,stride)}
        CVPixelBufferUnlockBaseAddress(frame,[])
        var format:CMVideoFormatDescription?
        guard CMVideoFormatDescriptionCreateForImageBuffer(allocator:nil,imageBuffer:frame,formatDescriptionOut:&format)==noErr,
              let format else{return false}
        var time=CMSampleTimingInfo(duration:.invalid,presentationTimeStamp:CMClockGetTime(CMClockGetHostTimeClock()),decodeTimeStamp:.invalid)
        var value:CMSampleBuffer?
        guard CMSampleBufferCreateReadyWithImageBuffer(allocator:nil,imageBuffer:frame,formatDescription:format,sampleTiming:&time,sampleBufferOut:&value)==noErr,
              let sample=value else{return false}
        if let array=CMSampleBufferGetSampleAttachmentsArray(sample,createIfNecessary:true) {
            let properties=unsafeBitCast(CFArrayGetValueAtIndex(array,0),to:CFMutableDictionary.self)
            CFDictionarySetValue(properties,Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),Unmanaged.passUnretained(kCFBooleanTrue).toOpaque())
        }
        renderer.enqueue(sample)
        return true
    }
}

var protectedSurface:ProtectedSurface?
@_cdecl("mc_present")
public func present(_ raw:UnsafeMutableRawPointer,_ width:Int32,_ height:Int32) {
    if let surface=protectedSurface {
        let success=autoreleasepool {surface.draw(Int(width),Int(height))}
        if !success {surface.invalidate()}
    }
    glDisable(GLenum(GL_SCISSOR_TEST))
    glClearColor(0,0,0,0)
    glClear(GLbitfield(GL_COLOR_BUFFER_BIT))
    glEnable(GLenum(GL_SCISSOR_TEST))
}
