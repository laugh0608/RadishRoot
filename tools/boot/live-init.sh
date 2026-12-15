#!/bin/sh
# 只在 Alpine initramfs 中由内核作为 PID 1 执行。无路径参数，不挂载任何磁盘。
[ "$$" = 1 ] && [ -f /rr-plan ] && [ -x /bin/busybox ] || exit 2
set -eu
bb=/bin/busybox
stage=init
writes=none
finish() {
    code=$?
    trap - EXIT
    if [ "$code" != 0 ]; then
        echo "RR:INSTALL:FAIL stage=$stage writes=$writes code=$code"
    fi
    "$bb" poweroff -f
}
trap finish EXIT
"$bb" mount -t devtmpfs devtmpfs /dev
exec </dev/console >/dev/console 2>&1
# UEFI 的终端控制序列可能没有换行，保证首条协议记录独占一行。
echo
"$bb" mount -t sysfs sysfs /sys
"$bb" mount -t proc proc /proc
/sbin/modprobe virtio_blk
read -r source_id target_id bytes digest blank < /rr-plan
[ "$source_id" != "$target_id" ] && [ "$bytes" = 1073741824 ] || exit 1
echo "RR:INSTALL:LIVE boot=ram"
stage=identity
src=
dst=
# 只允许恰好两张专用 VirtIO 整盘。既不按枚举顺序判断，也不接受分区路径。
for disk in /sys/block/vd*; do
    [ -f "$disk/serial" ] || exit 1
    device=/dev/${disk##*/}
    [ -b "$device" ] || exit 1
    id=$("$bb" cat "$disk/serial")
    ro=$("$bb" cat "$disk/ro")
    size=$("$bb" blockdev --getsize64 "$device")
    echo "device=$device serial=$id readonly=$ro bytes=$size"
    [ "$size" = "$bytes" ] || exit 1
    case "$id:$ro" in
        "$source_id:1") [ -z "$src" ] || exit 1; src=$device ;;
        "$target_id:0") [ -z "$dst" ] || exit 1; dst=$device ;;
        *) exit 1 ;;
    esac
done
[ -n "$src" ] && [ -n "$dst" ] && [ "$src" != "$dst" ] || exit 1
echo "RR:INSTALL:DISKS source=$source_id target=$target_id bytes=$bytes"
echo "devices source=$src readonly=1 target=$dst readonly=0"
verify() {
    sum=$("$bb" sha256sum "$1")
    if [ "${sum%% *}" != "$2" ]; then
        echo "digest mismatch device=$1 actual=${sum%% *} expected=$2"
        exit 1
    fi
}
stage=source
verify "$src" "$digest"
echo "RR:INSTALL:SOURCE sha256=$digest"
stage=blank
verify "$dst" "$blank"
echo "RR:INSTALL:BLANK sha256=$blank"
stage=write
writes=possible
echo "RR:INSTALL:WRITE target=$target_id"
"$bb" dd if="$src" of="$dst" bs=1048576 conv=fsync
stage=flush
"$bb" blockdev --flushbufs "$dst"
echo 'RR:INSTALL:FLUSH'
stage=readback
verify "$dst" "$digest"
echo "RR:INSTALL:READBACK sha256=$digest"
