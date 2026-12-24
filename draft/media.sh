#!/bin/bash
# Draft only: play silent music in the installed snap and use its media controls
python3 draft/demo_server.py >/tmp/demo.log 2>&1 &
sleep 1
D=~/snap/downtify-desktop/current/.local/share/dev.george.downtify/library.sqlite
snap run downtify-desktop >/tmp/app.log 2>&1 & sleep 12; pkill -f usr/bin/downtify-desktop; sleep 2
python3 - "$D" <<'P'
import sqlite3,sys,json
db=sqlite3.connect(sys.argv[1]); ids=[r[0] for r in db.execute('select id from tracks order by added desc')]; print('tracks',len(ids))
db.execute("insert or replace into meta values('player_state',?)",(json.dumps(dict(tracks=ids,order=list(range(len(ids))),cursor=0,position=0,volume=0.5,repeat='all',shuffle=False)),)); db.commit()
P
[ "$1" = local ] && python3 - "$D" <<'P'
import sqlite3,sys,os,wave,time
f=os.path.expanduser('~/song.wav'); w=wave.open(f,'wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100); w.writeframes(b'\0'*44100*4*90); w.close()
db=sqlite3.connect(sys.argv[1])
for (i,) in db.execute('select id from tracks').fetchall(): db.execute('insert or replace into local_files(track_id,path,size,downloaded_at,found) values(?,?,?,?,0)',(i,f,os.path.getsize(f),int(time.time())))
db.commit(); print('tracks local',db.execute('select count(*) from local_files').fetchone()[0])
P
snap run downtify-desktop >>/tmp/app.log 2>&1 & sleep 12
timeout 90 python3 draft/ctl.py
echo "tracks requests: $(grep -oE '"(GET|POST) [^ ?]+(stream|sign)[^"]*" [0-9]+' /tmp/demo.log | sort | uniq -c | tr '\n' ';')"
echo "tracks program: $(ps -eo args | grep -m1 'usr/bin/downtify-desktop' | cut -c1-90)"
echo "tracks bus: $(journalctl --user --no-pager 2>/dev/null | grep -iE 'mpris|dbus_bind' | tail -2 | cut -c1-250)"
busctl --user list | grep -i mpris || echo "no mpris name on the bus"
tail -5 /tmp/app.log
pkill -f usr/bin/downtify-desktop; kill %1
