#!/usr/bin/env bash
# 补齐拖尾的 part7，然后拼接全部分片
set -u

D="D:/weijiaguang/workbudd/work/2026-12-01-19-54-57/kb-pipeline/models"
F="$D/Qwen3-8B-Q4_K_M.gguf"
P7="${F}.part7"
URL="https://modelscope.cn/models/Qwen/Qwen3-8B-GGUF/resolve/master/Qwen3-8B-Q4_K_M.gguf"

# part7 的绝对区间
S=4624127199
END=5027783487
WANT=$((END - S + 1))

B=$(stat -c %s "$P7")
START=$((S + B))
R=$((END - START + 1))
echo "part7 已有 ${B} / 期望 ${WANT}，需补 ${R} bytes"

if [ "$R" -gt 0 ]; then
  N=6
  C=$((R / N + 1))
  for i in 0 1 2 3 4 5; do
    A=$((START + i * C))
    Z=$((A + C - 1))
    if [ $Z -gt $END ]; then Z=$END; fi
    if [ $A -gt $END ]; then break; fi
    curl -sL --retry 20 --retry-delay 2 --retry-all-errors \
         --speed-limit 1024 --speed-time 30 \
         -r "${A}-${Z}" -o "${P7}.sub${i}" "$URL" &
  done
  wait
  for i in 0 1 2 3 4 5; do
    if [ -f "${P7}.sub${i}" ]; then cat "${P7}.sub${i}" >> "$P7"; fi
  done
  rm -f "${P7}".sub*
fi

B2=$(stat -c %s "$P7")
echo "part7 补齐后 ${B2} / ${WANT}"
if [ "$B2" -ne "$WANT" ]; then
  echo "PART7_FAIL"
  exit 2
fi

# 按序拼接：主文件已有前 1798533120 字节，依次追加 part0..part7
for i in 0 1 2 3 4 5 6 7; do
  cat "${F}.part${i}" >> "$F"
done
rm -f "${F}".part*

FINAL=$(stat -c %s "$F")
echo "最终 ${FINAL} / 5027783488"
if [ "$FINAL" -eq 5027783488 ]; then
  echo "SIZE_OK"
else
  echo "SIZE_MISMATCH"
  exit 3
fi
