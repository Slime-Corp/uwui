B=target/release
for low in "" 1; do
  if [ -n "$low" ]; then export LOW=1; fi
  $B/with-wgpu image w$low.raw >/dev/null; $B/with-ash image a$low.raw >/dev/null
done; unset LOW
python3 - <<'P'
for s in ("","1"):
    a,b=open(f"w{s}.raw","rb").read(),open(f"a{s}.raw","rb").read()
    print("image",s or "0",len(a)==len(b),"differing",sum(x!=y for x,y in zip(a,b)),"non-black",sum(1 for x in a[::4] if x))
P
echo "gpu $(cat /sys/class/drm/card*/device/gpu_busy_percent | tr '\n' ' ') load $(cut -d' ' -f1 /proc/loadavg)"
for r in 1 2 3; do $B/with-wgpu; $B/with-ash; done
