#!/bin/sh
set -e

echo 'options ec_sys write_support=1' > /etc/modprobe.d/ec_sys.conf
echo 'ec_sys' > /etc/modules-load.d/ec_sys.conf

cat <<'EOF' > /etc/udev/rules.d/99-msiflow-rapl.rules
ACTION=="add|change", SUBSYSTEM=="powercap", KERNEL=="intel-rapl:0", RUN+="/bin/sh -c 'chmod a+r /sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj 2>/dev/null || true'"
EOF

modprobe ec_sys write_support=1 2>/dev/null || true
udevadm control --reload-rules 2>/dev/null || true
udevadm trigger --subsystem-match=powercap 2>/dev/null || true
chmod o+rx /sys/kernel/debug /sys/kernel/debug/ec /sys/kernel/debug/ec/ec0 2>/dev/null || true
chmod 666 /sys/kernel/debug/ec/ec0/io 2>/dev/null || true
chmod a+r /sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj 2>/dev/null || true