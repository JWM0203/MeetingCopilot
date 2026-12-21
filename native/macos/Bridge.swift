import AppKit
import CryptoKit
import Security
import ServiceManagement

// All window and menu entry points are called on the eframe main thread.
private func view(_ raw: UnsafeMutableRawPointer) -> NSView {
    Unmanaged<NSView>.fromOpaque(raw).takeUnretainedValue()
}
@_cdecl("mc_english")
public func english() -> Bool {
    !(Locale.preferredLanguages.first ?? "en").hasPrefix("zh")
}
@_cdecl("mc_visibility")
public func visibility(_ raw: UnsafeMutableRawPointer, _ hidden: Bool) -> Bool {
    guard let w = view(raw).window else { return false }
    // Leave the drawable alive so eframe keeps dispatching hotkeys and menu actions.
    w.ignoresMouseEvents = hidden
    w.alphaValue = hidden ? 0 : 1
    if hidden { w.resignKey() } else {
        NSApp.activate(ignoringOtherApps: true)
        w.makeKeyAndOrderFront(nil)
    }
    return w.alphaValue == (hidden ? 0 : 1)
}
private weak var material: NSVisualEffectView?
@_cdecl("mc_glass")
public func glass(_ raw: UnsafeMutableRawPointer, _ on: Bool) {
    guard let window = view(raw).window, let content = window.contentView else { return }
    window.backgroundColor = .clear
    window.isOpaque = false
    window.hasShadow = protectedSurface == nil
    if protectedSurface != nil {resumeMaterial=on}
    window.titleVisibility = .hidden
    // Place the effect behind the OpenGL surface rather than over the controls.
    if !on || protectedSurface != nil {
        // AppKit may retain the detached view until its autorelease pool drains.
        material?.removeFromSuperview()
        material = nil
        return
    }
    if material != nil { return }
    let effect = NSVisualEffectView(frame: content.frame)
    effect.blendingMode = .behindWindow
    effect.material = .hudWindow
    effect.state = .active
    effect.autoresizingMask = [.width, .height]
    effect.wantsLayer = true
    effect.layer?.cornerRadius = 12
    effect.layer?.masksToBounds = true
    content.superview?.addSubview(effect, positioned:.below, relativeTo:content)
    material = effect
}
@_cdecl("mc_outline")
public func outline(_ raw: UnsafeMutableRawPointer) -> Bool {
    guard let v = view(raw).window?.contentView else { return false }
    v.wantsLayer = true
    v.layer?.cornerRadius = 12
    v.layer?.masksToBounds = true
    material?.frame = v.frame
    protectedSurface?.resize()
    return true
}

private final class Tray: NSObject {
    let status = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    var pending = [Int32]()
    var previous = -1
    override init() {
        super.init()
        status.button?.image = NSImage(systemSymbolName:"waveform", accessibilityDescription:"MeetingCopilot")
        NSAppleEventManager.shared().setEventHandler(self, andSelector:#selector(reopen(_:reply:)),
            forEventClass:AEEventClass(kCoreEventClass), andEventID:AEEventID(kAEReopenApplication))
    }
    // Reopening from the Dock restores a hidden window but never drops its
    // capture protection. The status menu is visible on a remote desktop.
    @objc func reopen(_ event:NSAppleEventDescriptor, reply:NSAppleEventDescriptor) {
        pending.append(1)
        guard previous >= 0, previous & 4 != 0 else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, self.previous & 4 != 0, let button=self.status.button else {return}
            button.performClick(nil)
        }
    }
    func update(_ flags:Int) {
        guard flags != previous else {return}
        previous = flags
        let en = flags & 1 != 0, hidden = flags & 2 != 0
        let menu = NSMenu()
        func add(_ title:String, _ tag:Int) {
            let item=NSMenuItem(title:title, action:#selector(choose(_:)), keyEquivalent:"")
            item.tag=tag
            item.target=self
            menu.addItem(item)
        }
        if flags & 4 != 0 {add(en ? "Disable protection and show" : "关闭隐身并显示窗口",7)}
        else {add(en ? "Enable protection" : "开启隐身",6)}
        if hidden { add(en ? "Show window" : "显示主窗口",1) }
        else { add(en ? "Hide window" : "隐藏主窗口",2) }
        menu.addItem(.separator())
        add(en ? "Settings" : "设置",3)
        add(en ? "Audio settings" : "音频设置",4)
        menu.addItem(.separator())
        add(en ? "Quit" : "退出",5)
        status.menu=menu
    }
    @objc func choose(_ item:NSMenuItem) {pending.append(Int32(item.tag))}
    func remove() {
        NSAppleEventManager.shared().removeEventHandler(forEventClass:AEEventClass(kCoreEventClass),
            andEventID:AEEventID(kAEReopenApplication))
        NSStatusBar.system.removeStatusItem(status)
    }
}
private var tray: Tray?
@_cdecl("mc_menu")
public func menu(_ flags:Int32) -> Int32 {
    if flags == -1 {tray?.remove();tray=nil;return 0}
    if tray == nil {tray=Tray()}
    if flags >= 0 {tray?.update(Int(flags));return tray?.status.button != nil ? 1 : 0}
    guard let tray, !tray.pending.isEmpty else {return 0}
    return tray.pending.removeFirst()
}

@_cdecl("mc_login")
public func login(_ on: Bool) -> Bool {
    do {
        let app=SMAppService.mainApp
        if on {try app.register()} else {try app.unregister()}
        return on ? app.status == .enabled : app.status == .notRegistered
    } catch {return false}
}

// Only the 256-bit AES key belongs in the login keychain. The document
// index and profile can exceed keychain item size limits.
private let ephemeral = SymmetricKey(size: .bits256)
private func key(_ create:Bool) -> SymmetricKey? {
    let base: [String:Any] = [
        kSecClass as String:kSecClassGenericPassword,
        kSecAttrService as String:"com.jwm0203.MeetingCopilotNative",
        kSecAttrAccount as String:"profile-v1"
    ]
    var query = base
    query[kSecReturnData as String] = true
    var result:CFTypeRef?
    let found=SecItemCopyMatching(query as CFDictionary,&result)
    if found == errSecSuccess, let data=result as? Data, data.count == 32 {return SymmetricKey(data:data)}
    guard create && found == errSecItemNotFound else {
        if found != errSecSuccess {
            FileHandle.standardError.write(Data("MeetingCopilot keychain lookup: \(found)\n".utf8))
        }
        return nil
    }
    var add=base
    let fresh=SymmetricKey(size:.bits256)
    add[kSecValueData as String] = fresh.withUnsafeBytes { Data($0) }
    // This profile uses the existing file-based login keychain and its default
    // item ACL. kSecAttrAccessible is valid for the data protection keychain,
    // not this backend. Do not move or recreate an existing profile key.
    let status = SecItemAdd(add as CFDictionary,nil)
    if status == errSecDuplicateItem {return key(false)}
    if status != errSecSuccess {
        FileHandle.standardError.write(Data("MeetingCopilot keychain add: \(status)\n".utf8))
    }
    return status == errSecSuccess ? fresh : nil
}
@_cdecl("mc_crypt")
public func crypt(_ src:UnsafePointer<UInt8>, _ n:Int, _ seal:Bool, _ testing:Bool,
                  _ dst:UnsafeMutablePointer<UInt8>, _ capacity:Int) -> Int {
    autoreleasepool {
        guard let secret = testing ? ephemeral : key(seal) else {return -1}
        let bytes=Data(bytes:src,count:n)
        do {
            let output:Data
            if seal {
                guard let body=try AES.GCM.seal(bytes,using:secret).combined else { return -1 }
                output=body
            } else {
                output=try AES.GCM.open(AES.GCM.SealedBox(combined:bytes),using:secret)
            }
            guard output.count <= capacity else {return -1}
            output.copyBytes(to:dst,count:output.count)
            return output.count
        } catch {return -1}
    }
}
@_cdecl("mc_digest")
public func digest(_ src:UnsafePointer<UInt8>, _ n:Int, _ dst:UnsafeMutablePointer<UInt8>) {
    Data(SHA256.hash(data:Data(bytes:src,count:n))).copyBytes(to:dst,count:32)
}

@_cdecl("mc_icon")
public func icon(_ name:UnsafePointer<CChar>, _ rgba:UnsafeMutablePointer<UInt8>) -> Bool {
    guard let image = NSImage(systemSymbolName:String(cString:name),accessibilityDescription:nil),
        let bitmap = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:64,pixelsHigh:64,bitsPerSample:8,
            samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bitmapFormat:[],bytesPerRow:256,bitsPerPixel:32),
        let context = NSGraphicsContext(bitmapImageRep:bitmap), let data=bitmap.bitmapData else {return false}
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current=context
    context.cgContext.clear(CGRect(x:0,y:0,width:64,height:64))
    let factor=60/max(image.size.width,image.size.height)
    let w=image.size.width*factor, h=image.size.height*factor
    image.draw(in:NSRect(x:(64-w)/2,y:(64-h)/2,width:w,height:h))
    NSGraphicsContext.restoreGraphicsState()
    for i in stride(from:3,to:64*64*4,by:4){rgba[i]=data[i]}
    return true
}

@_cdecl("mc_check_mic_permission")
public func checkMicPermission()->Bool {
    let app=NSApplication.shared
    app.setActivationPolicy(.regular)
    app.activate(ignoringOtherApps:true)
    return requestMicrophoneForCheck()
}

private var resumeMaterial = false
@_cdecl("mc_shield")
public func shield(_ raw:UnsafeMutableRawPointer,_ mode:Int32)->Int32 {
    guard let w=view(raw).window, let v=w.contentView else{return -1}
    if mode==1 {
        if protectedSurface == nil {resumeMaterial = material != nil}
        // macOS 15.4 can keep .none even after setting .readOnly again.
        // Only the removable video layer owns protected content.
        w.hasShadow=false
        glass(raw,false)
        protectedSurface=ProtectedSurface(v)
        w.hasShadow=false
    } else if mode==0 && protectedSurface != nil {
        protectedSurface=nil
        glass(raw,resumeMaterial)
    }
    if let layer=protectedSurface {
        if !layer.ready {
            layer.invalidate()
            return -1
        }
        return 1
    }
    return 0
}
