#!/bin/sh
# xtask 唯一编排入口；普通文件磁盘由本次任务创建。guest 退出后才允许调用。
set -eu
export LC_ALL=C.UTF-8 MTOOLSRC=/dev/null
mode=$1
offset=$2
length=$3
disk="/disk/disk.raw@@$offset"
cd /output
dpkg-query -W -f='${Package}\t${Version}\n' mtools dosfstools
case "$mode" in
  prepare|prepare-near-full)
    if [ "$mode" = prepare-near-full ]; then
      # 保留 GPT 分区边界，在专用 DATA 内格式化一个较小的合法 FAT32 文件系统。
      test "$length" -ge 37748736
      test "$((offset % 512))" -eq 0
      disk=near-full.fat
      test ! -e "$disk"
      truncate -s 37748736 "$disk"
      mkfs.fat -F 32 -S 512 -s 1 -i 52524655 -n RRTEST "$disk"
    fi
    while IFS= read -r name; do
      mmd -i "$disk" "::/$name"
    done < /inputs/directories.txt
    while IFS="$(printf '\t')" read -r id name; do
      mcopy -i "$disk" "/inputs/$id.bin" "::/$name"
    done < /inputs/files.tsv
    if [ "$mode" = prepare-near-full ]; then
      mdir -i "$disk" ::/ > free-before-fill.txt
      free=$(sed -n 's/^[[:space:]]*\([0-9 ][0-9 ]*\) bytes free[[:space:]]*$/\1/p' free-before-fill.txt | tr -d ' ')
      test "$free" -gt 512
      truncate -s "$((free - 512))" fill.bin
      mcopy -i "$disk" fill.bin ::/fill.bin
      mdir -i "$disk" ::/ > free-after-fill.txt
      fsck.fat -n "$disk" > fixture-fsck.txt
      dd if="$disk" of=/disk/disk.raw bs=512 seek="$((offset / 512))" conv=notrunc status=none
    fi
    ;;
  verify|observe|observe-file|observe-copy|observe-interruption)
    if [ "$mode" = observe-interruption ]; then
      result=0
      mdir -b -s -i "$disk" ::/ > paths.txt 2> paths-error.txt || result=$?
      printf '%s\n' "$result" > paths-exit.txt
    else
      mdir -b -s -i "$disk" ::/ > paths.txt
    fi
    while IFS="$(printf '\t')" read -r id name; do
        test ! -e "$id.bin"
        mcopy -i "$disk" "::/$name" "$id.bin"
        cmp "/inputs/$id.bin" "$id.bin"
    done < /inputs/files.tsv
    if [ "$mode" = observe-file ]; then
      mcopy -i "$disk" ::/failed.txt failed.bin
      test ! -s failed.bin
    fi
    if [ "$mode" = observe-copy ] || [ "$mode" = observe-interruption ]; then
      result=0
      mcopy -i "$disk" ::/replace.bin observed-copy.bin > observe-copy.txt 2>&1 || result=$?
      printf '%s\n' "$result" > observe-copy-exit.txt
    fi
    test ! -e data.fat
    dd if=/disk/disk.raw of=data.fat bs=4M skip="$offset" count="$length" \
      iflag=skip_bytes,count_bytes conv=sparse status=none
    set +e
    fsck.fat -n data.fat > fsck.txt 2>&1
    result=$?
    set -e
    printf '%s\n' "$result" > fsck-exit.txt
    if [ "$mode" = verify ]; then test "$result" = 0; fi
    ;;
  diagnostic|workbench-diagnostic)
    mdir -b -s -i "$disk" ::/ > paths.txt
    if [ "$mode" = workbench-diagnostic ]; then
      mcopy -i "$disk" ::/keep.json keep.bin
      mcopy -i "$disk" '::/new report.json' diagnostic-created.json
      mcopy -i "$disk" ::/replace.json diagnostic-replaced.json
    else
      mcopy -i "$disk" ::/report.json diagnostic-report.json
      mcopy -i "$disk" ::/focused.json diagnostic-focused.json
    fi
    dd if=/disk/disk.raw of=data.fat bs=4M skip="$offset" count="$length" \
      iflag=skip_bytes,count_bytes conv=sparse status=none
    set +e
    fsck.fat -n data.fat > fsck.txt 2>&1
    result=$?
    set -e
    printf '%s\n' "$result" > fsck-exit.txt
    test "$result" = 0
    ;;
  diagnostic-failure|workbench-diagnostic-failure)
    mdir_result=0
    mdir -b -s -i "$disk" ::/ > paths.txt 2> paths-error.txt || mdir_result=$?
    printf '%s\n' "$mdir_result" > paths-exit.txt
    if [ "$mode" = workbench-diagnostic-failure ]; then
      # 任何一项异常仍保留其他独立观察，由 xtask 检查每个退出码和原件。
      for name in keep failed; do
        copy_result=0
        mcopy -i "$disk" "::/$name.json" "$name.bin" > "$name-copy.txt" 2>&1 || copy_result=$?
        printf '%s\n' "$copy_result" > "$name-copy-exit.txt"
      done
    else
      copy_result=0
      mcopy -i "$disk" ::/report.json diagnostic-report.json > report-copy.txt 2>&1 || copy_result=$?
      printf '%s\n' "$copy_result" > report-copy-exit.txt
    fi
    dd if=/disk/disk.raw of=data.fat bs=4M skip="$offset" count="$length" \
      iflag=skip_bytes,count_bytes conv=sparse status=none
    set +e
    fsck.fat -n data.fat > fsck.txt 2>&1
    result=$?
    set -e
    printf '%s\n' "$result" > fsck-exit.txt
    ;;
  *) exit 2 ;;
esac
