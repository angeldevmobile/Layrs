import asyncio, ctypes, os, threading
from ctypes import wintypes as w
import layrs as ly
u,k=ctypes.windll.user32,ctypes.windll.kernel32; u.SetProcessDPIAware()
got=[]; states=[]
@ly.app(title="LayrsDrop", size=(500,300))
def main():
    with ly.row(gap=20,p=20):
        ly.box(w=200,h=200,bg="subtle",on_files=lambda f: got.append(("a",f)))
        ly.box(w=200,h=200,bg="subtle",on_files=lambda f: got.append(("b",f)))
GUID=ctypes.c_byte*16
IID=GUID.from_buffer_copy(bytes.fromhex("0e01000000000000c000000000000046"))
def data(paths):
    from ctypes import byref,c_void_p,POINTER
    sh=ctypes.windll.shell32
    g=lambda h: GUID.from_buffer_copy(__import__("uuid").UUID(h).bytes_le)
    sh.SHParseDisplayName.argtypes=[ctypes.c_wchar_p,c_void_p,POINTER(c_void_p),w.DWORD,c_void_p]
    ids=(c_void_p*len(paths))()
    for i,f in enumerate(paths):
        x=c_void_p(); sh.SHParseDisplayName(f,None,byref(x),0,None); ids[i]=x
    arr=c_void_p(); r1=sh.SHCreateShellItemArrayFromIDLists(len(paths),ids,byref(arr))
    obj=c_void_p(); r2=call(arr,3,(c_void_p,)*4,None,byref(g("B8C0BD9F-ED24-455c-83E6-D5390C4FE8C4")),byref(g("0000010e-0000-0000-C000-000000000046")),byref(obj))
    print("obj",hex(r1&0xffffffff),hex(r2&0xffffffff)); return obj
def call(obj,i,types,*a):
    vt=ctypes.cast(ctypes.cast(obj,ctypes.POINTER(ctypes.c_void_p))[0],ctypes.POINTER(ctypes.c_void_p))
    return ctypes.WINFUNCTYPE(ctypes.c_long,ctypes.c_void_p,*types)(vt[i])(obj,*a)
HOOK=ctypes.WINFUNCTYPE(ctypes.c_ssize_t,ctypes.c_int,w.WPARAM,w.LPARAM)
todo=[]
u.CallNextHookEx.argtypes=[ctypes.c_void_p,ctypes.c_int,w.WPARAM,w.LPARAM]; u.CallNextHookEx.restype=ctypes.c_ssize_t
@HOOK
def hook(code,a,b):
    if todo: todo.pop(0)()
    return u.CallNextHookEx(None,code,a,b)
@ly.on_start
async def go():
    await asyncio.sleep(1)
    h=u.FindWindowW(None,"LayrsDrop"); u.GetPropW.restype=ctypes.c_void_p
    target=u.GetPropW(h,"OleDropTargetInterface"); print("target",bool(target))
    s=u.GetDpiForWindow(h)/96; pt=w.POINT(int(320*s),int(100*s)); u.ClientToScreen(h,ctypes.byref(pt))
    old=w.POINT(); u.GetCursorPos(ctypes.byref(old)); u.SetCursorPos(pt.x,pt.y)
    tid=u.GetWindowThreadProcessId(h,None); keep={}
    here=os.path.dirname(os.path.abspath(__file__)); files=[os.path.join(here,n) for n in ("windows.py","windows_files.py")]
    eff=w.DWORD(7); V=ctypes.c_void_p
    def enter():
        keep["d"]=data(files); print("enter",call(target,3,(V,w.DWORD,ctypes.c_longlong,V),keep["d"],1,0,ctypes.addressof(eff)),'effect',eff.value)
        hd=(ctypes.c_byte*32)(); fmt=(ctypes.c_byte*32)(); ctypes.memmove(fmt,(ctypes.c_ushort*1)(15),2); ctypes.memmove(ctypes.addressof(fmt)+16,(ctypes.c_int*3)(1,-1,1),12); r=call(keep['d'],3,(V,V),ctypes.addressof(fmt),ctypes.addressof(hd)); q=ctypes.windll.shell32.DragQueryFileW; q.argtypes=[V,w.UINT,V,w.UINT]; g=ctypes.cast(ctypes.addressof(hd)+8,ctypes.POINTER(V))[0]; print('getdata',hex(r&0xffffffff),q(g,0xffffffff,None,0) if r==0 else None)
    def drop(): print("drop",call(target,6,(V,w.DWORD,ctypes.c_longlong,V),keep["d"],0,0,ctypes.addressof(eff)))
    u.SetWindowsHookExW.argtypes=[ctypes.c_int,HOOK,w.HINSTANCE,w.DWORD]
    hk=u.SetWindowsHookExW(3,hook,None,tid)
    import layrs.app as _a, importlib; A=importlib.import_module("layrs.app"); old_h=A._handle
    def spy(b,c):
        print("events",b); old_h(b,c)
    A._handle=spy
    c=w.POINT(); u.GetCursorPos(ctypes.byref(c)); print("cursor",c.x,c.y,"wanted",pt.x,pt.y,"scale",s)
    for f in (enter,drop):
        todo.append(f); u.PostThreadMessageW(tid,0,0,0); u.PostMessageW(h,0,0,0); await asyncio.sleep(.6)
    u.UnhookWindowsHookEx(hk); u.SetCursorPos(old.x,old.y); print(got); ly.quit()
ly.run()
