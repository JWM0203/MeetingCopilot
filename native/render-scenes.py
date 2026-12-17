"""Capture only the bundled prototype scenery for the optional in-memory walkthrough."""
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parent
source = root.parent / "docs/prototypes/meeting-desk/index.html"
dest = root / "demo"
dest.mkdir(exist_ok=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge",headless=True)
    page = browser.new_page(viewport=dict(width=940,height=560))
    page.goto(source.as_uri())
    page.add_style_tag(content="#shell * {display:none!important} #dock,#shade,#menu,#restore,#toast {display:none!important} #shell {background:none!important;box-shadow:none!important;outline:none!important;} body > :not(#scenery):not(#shell){visibility:hidden!important}")
    for scene in ("lake", "conference", "document"):
        for frost in (True,False):
            page.evaluate("([scene,frost])=>{Object.assign(prefs,{scene,frost});refreshGlass()}",[scene,frost])
            page.wait_for_timeout(285)
            page.screenshot(path=str(dest/(scene+("-blur" if frost else "")+".jpg")), quality=91, animations="disabled")
    browser.close()
