// AppKit smoke test. Append to Bridge.swift in a temporary main.swift, then
// compile with Audio.swift and Protection.swift. Requires an interactive login, no device access.
import OpenGL.GL3
import AVFoundation

// Browsing and refreshing settings must leave microphone authorization alone.
let beforeAudioList=AVCaptureDevice.authorizationStatus(for:.audio)
var foundDevices=[Int](repeating:0,count:2)
for input in [false,true] {
    var count=0
    deviceNames(input,&count) {ptr,name in
        let label=String(cString:name)
        precondition(!label.isEmpty && label != "MeetingCopilot Internal Tap")
        ptr.assumingMemoryBound(to:Int.self).pointee += 1
    }
    foundDevices[input ? 1 : 0]=count
}
precondition(beforeAudioList==AVCaptureDevice.authorizationStatus(for:.audio))
print("metadata-only device counts",foundDevices,"mic authorization unchanged",beforeAudioList.rawValue)
let application = NSApplication.shared
application.setActivationPolicy(.accessory)
let window = NSWindow(contentRect:NSRect(x:0,y:0,width:320,height:200),
                      styleMask:.borderless,backing:.buffered,defer:false)
let content = window.contentView!
let raw = Unmanaged.passUnretained(content).toOpaque()
glass(raw,true)
precondition(outline(raw))
precondition(material != nil)
precondition(content.layer?.cornerRadius == 12)
precondition(visibility(raw,true))
precondition(window.ignoresMouseEvents && window.alphaValue == 0)
precondition(visibility(raw,false))
precondition(!window.ignoresMouseEvents && window.alphaValue == 1)
let attributes:[NSOpenGLPixelFormatAttribute] = [UInt32(NSOpenGLPFADoubleBuffer),0]
guard let pf=NSOpenGLPixelFormat(attributes:attributes), let gl=NSOpenGLContext(format:pf,share:nil) else{exit(2)}
gl.view=content
gl.makeCurrentContext()
let initialSharing = window.sharingType
for cycle in 1...2 {
    guard shield(raw,1)==1, !window.hasShadow, material==nil, window.sharingType == initialSharing else{print("shield on failed");exit(3)}
    for _ in 0...5 {
        glClearColor(0.2,0.75,0.5,1)
        glClear(GLbitfield(GL_COLOR_BUFFER_BIT))
        present(raw,320,200)
        var pixel=[UInt8](repeating:255,count:4)
        glReadPixels(10,10,1,1,GLenum(GL_RGBA),GLenum(GL_UNSIGNED_BYTE),&pixel)
        gl.flushBuffer()
        RunLoop.current.run(until:Date().addingTimeInterval(0.07))
        guard pixel[0...2].allSatisfy({$0==0}) else{print("clear failed",pixel);exit(4)}
    }
    let video=protectedSurface!.video
    print("cycle", cycle,"readback",shield(raw,-1),"status",video.sampleBufferRenderer.status.rawValue,"obscured",video.isOutputObscuredDueToInsufficientExternalProtection)
    guard video.sampleBufferRenderer.status == .rendering,shield(raw,-1)==1 else{print("render failed");exit(5)}
    if cycle == 2 {
        protectedSurface?.invalidate()
        glClearColor(1,0,0,1)
        glClear(GLbitfield(GL_COLOR_BUFFER_BIT))
        present(raw,320,200)
        var pixel=[UInt8](repeating:255,count:4)
        glReadPixels(1,1,1,1,GLenum(GL_RGBA),GLenum(GL_UNSIGNED_BYTE),&pixel)
        guard shield(raw,-1) == -1,pixel[0]==0 else{print("unsafe fallback");exit(7)}
    }
    guard shield(raw,0)==0,window.sharingType == initialSharing,window.hasShadow,material != nil,protectedSurface == nil else{print("restore failed",shield(raw,-1),window.hasShadow,material != nil,protectedSurface == nil,window.sharingType.rawValue,resumeMaterial);exit(6)}
}
gl.clearDrawable()
window.orderOut(nil)
glass(raw,false)
precondition(material?.superview == nil)
glass(raw,true)
precondition(material?.superview === content.superview && material != nil)
glass(raw,false)
print("window, material, corners, hide and restore OK")

for flags in 0...7 {
    precondition(menu(Int32(flags)) == 1)
    let items = tray!.status.menu!.items.filter{!$0.isSeparatorItem}
    let isHidden = flags & 2 != 0
    let en = flags & 1 != 0
    let guarded = flags & 4 != 0
    let titles = en
        ? [guarded ? "Disable protection and show" : "Enable protection", isHidden ? "Show window" : "Hide window","Settings","Audio settings","Quit"]
        : [guarded ? "关闭隐身并显示窗口" : "开启隐身", isHidden ? "显示主窗口" : "隐藏主窗口","设置","音频设置","退出"]
    precondition(items.map{$0.title} == titles)
    precondition(items.map{$0.tag} == [guarded ? 7 : 6, isHidden ? 1 : 2, 3, 4, 5])
    tray!.reopen(NSAppleEventDescriptor.null(), reply:NSAppleEventDescriptor.null())
    precondition(menu(-2) == 1 && menu(-2) == 0)
    for item in items {
        precondition(application.sendAction(item.action!, to:item.target, from:item))
        precondition(menu(-2) == item.tag)
    }
    precondition(menu(-2) == 0)
}
precondition(menu(-1) == 0)
precondition(tray == nil)
print("menu localization, explicit protection actions and safe Dock reopen OK")
for symbol in ["chevron.down","plus","xmark","ellipsis","gearshape","mic",
               "camera.viewfinder","arrow.clockwise","arrow.up","play.fill",
               "pause.fill","clock.arrow.circlepath","character.bubble",
               "doc.on.doc","speaker.wave.2","video","photo","doc.text","eye.slash"] {
    var pixels = [UInt8](repeating:0,count:64*64*4)
    precondition(icon(symbol,&pixels) && pixels.contains(where:{$0>0}), symbol)
}
print("19 SF Symbols OK")
