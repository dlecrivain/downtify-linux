"""Talk to the app the way the desktop does: tray menu, then MPRIS."""
import sys, time, gi
from gi.repository import Gio, GLib
b=Gio.bus_get_sync(Gio.BusType.SESSION)
def call(n,p,i,m,a=None): return b.call_sync(n,p,i,m,a,None,0,4000,None).unpack()
names=lambda: call('org.freedesktop.DBus','/','org.freedesktop.DBus','ListNames')[0]
def tray(label):
    for n in names():
        if not n.startswith(':'): continue
        for k in range(1,3):
            for path in (f'/org/ayatana/NotificationItem/tray_icon_tray_app_{x}/Menu' for x in []): pass
        try: x=call(n,'/org/ayatana/NotificationItem','org.freedesktop.DBus.Introspectable','Introspect')[0]
        except GLib.Error: continue
        import re
        for c in re.findall(r'<node name="([^"]+)"',x):
            p=f'/org/ayatana/NotificationItem/{c}/Menu'
            _,root=call(n,p,'com.canonical.dbusmenu','GetLayout',GLib.Variant('(iias)',(0,-1,['label'])))
            for it in root[2]:
                if it[1].get('label','').replace('_','')==label:
                    call(n,p,'com.canonical.dbusmenu','Event',GLib.Variant('(isvu)',(it[0],'clicked',GLib.Variant('i',0),0))); return True
            print('menu:',[it[1].get('label') for it in root[2]])
    return False
def mpris():
    for n in names():
        if n.startswith('org.mpris.MediaPlayer2.'): return n
def state(t):
    time.sleep(1.5); n=mpris()
    if not n: print(t,'| pas de MPRIS'); return
    g=call(n,'/org/mpris/MediaPlayer2','org.freedesktop.DBus.Properties','GetAll',GLib.Variant('(s)',('org.mpris.MediaPlayer2.Player',)))[0]
    m=g['Metadata']; print(t,'|',g['PlaybackStatus'],'|',m.get('xesam:title'),'|',m.get('xesam:artist'),'|',m.get('xesam:album'),'| art',m.get('mpris:artUrl'),'| pos',round(call(n,'/org/mpris/MediaPlayer2','org.freedesktop.DBus.Properties','Get',GLib.Variant('(ss)',('org.mpris.MediaPlayer2.Player','Position')))[0]/1e6))
def cmd(m,a=None): call(mpris(),'/org/mpris/MediaPlayer2','org.mpris.MediaPlayer2.Player',m,a)
t0=time.time(); print('tray Play:',tray('Play'))
while not mpris() and time.time()-t0<40: time.sleep(1)
print('mpris after %.0f s:'%(time.time()-t0),mpris()); state('lecture')
if mpris():
    print('nom',mpris(),'| identité',call(mpris(),'/org/mpris/MediaPlayer2','org.freedesktop.DBus.Properties','Get',GLib.Variant('(ss)',('org.mpris.MediaPlayer2','Identity')))[0])
    cmd('Next'); state('Next'); cmd('Previous'); state('Previous'); cmd('Pause'); state('Pause'); cmd('PlayPause'); state('PlayPause')
    cmd('Seek',GLib.Variant('(x)',(60_000_000,))); state('Seek +60s')
