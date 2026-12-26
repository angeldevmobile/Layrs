import asyncio, ctypes, sys
from ctypes import wintypes
import layrs as ly
u=ctypes.windll.user32; u.SetProcessDPIAware()
opened=ly.state(False); count=ly.state(0); log=[]
@ly.app(title="LayrsMain", size=(500,300))
def main():
    ly.text(lambda: f"main {count()}")
    with ly.window(opened, title=lambda: f"LayrsSecond {count()}", size=(400,260), p=20) as w:
        ly.button("Add", on_click=lambda: count.set(count()+1), align_self="start")
        ly.text(count)
def titles():
    found=[]
    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(h,_):
        b=ctypes.create_unicode_buffer(200); u.GetWindowTextW(h,b,200)
        if b.value.startswith("Layrs") and u.IsWindowVisible(h): found.append((b.value,h))
        return True
    u.EnumWindows(each,0); return dict(found)
@ly.on_start
async def go():
    await asyncio.sleep(1); print("start",list(titles()))
    opened.set(True); await asyncio.sleep(1); t=titles(); print("open",list(t))
    h=t["LayrsSecond 0"]
    s=u.GetDpiForWindow(h)/96
    pos=(int(40*s)<<16)|int(35*s)
    for m in (0x200,0x201,0x202): u.PostMessageW(h,m,1 if m==0x201 else 0,pos)
    await asyncio.sleep(.6); print("clicked",count(),list(titles()))
    u.PostMessageW(h,0x10,0,0); await asyncio.sleep(.6); print("closed",opened(),list(titles()))
    opened.set(True); await asyncio.sleep(.8); print("again",list(titles()))
    u.PostMessageW(titles()["LayrsMain"],0x10,0,0)
ly.run(); print("exit")
