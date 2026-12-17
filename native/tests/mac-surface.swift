// AppKit smoke test. Append to Bridge.swift in a temporary main.swift, then
// compile with Audio.swift. Requires an interactive login, no device access.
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
window.orderOut(nil)
glass(raw,false)
precondition(material?.superview == nil)
glass(raw,true)
precondition(material?.superview === content.superview && material != nil)
glass(raw,false)
print("window, material, corners, hide and restore OK")

for flags in 0...3 {
    precondition(menu(Int32(flags)) == 1)
    let items = tray!.status.menu!.items.filter{!$0.isSeparatorItem}
    let isHidden = flags & 2 != 0
    let en = flags & 1 != 0
    let titles = en
        ? [isHidden ? "Show window" : "Hide window","Settings","Audio settings","Quit"]
        : [isHidden ? "显示主窗口" : "隐藏主窗口","设置","音频设置","退出"]
    precondition(items.map{$0.title} == titles)
    for item in items {
        precondition(application.sendAction(item.action!, to:item.target, from:item))
        precondition(menu(-2) == item.tag)
    }
    precondition(menu(-2) == 0)
}
precondition(menu(-1) == 0)
precondition(tray == nil)
print("menu localization and all four actions OK")
for symbol in ["chevron.down","plus","xmark","ellipsis","gearshape","mic",
               "camera.viewfinder","arrow.clockwise","arrow.up","play.fill",
               "pause.fill","clock.arrow.circlepath","character.bubble",
               "doc.on.doc","speaker.wave.2","video","photo","doc.text","eye.slash"] {
    var pixels = [UInt8](repeating:0,count:64*64*4)
    precondition(icon(symbol,&pixels) && pixels.contains(where:{$0>0}), symbol)
}
print("19 SF Symbols OK")
