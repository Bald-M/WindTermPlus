export LC_ALL=C
test -r /proc/stat && test -r /proc/net/dev || exit 1
echo WTP1
echo "$SSH_CONNECTION" | awk '{print "ip", $3}'
awk 'NR==1 { print "time", $1 }' /proc/uptime
awk '{ print "load", $1, $2, $3 }' /proc/loadavg
awk '/^cpu / { print; exit }' /proc/stat
awk '/^(MemTotal|MemAvailable|SwapTotal|SwapFree):/ {print $1, $2}' /proc/meminfo
awk 'NR>2 { sub(/:/," "); if ($1!="lo") print "net", $1, $2, $10 }' /proc/net/dev
ps -eo pid=,ppid=,rss=,pcpu=,comm= --sort=-pcpu 2>/dev/null |
    awk -v me="$$" '$1!=me && $2!=me { print "proc", $3, $4, $5; if (++n==4) exit }'
echo END
