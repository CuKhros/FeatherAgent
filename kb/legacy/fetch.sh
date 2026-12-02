#!/usr/bin/env bash
# 多连接分片续传 Qwen3-8B GGUF
# 单连接被限速到 ~2.7 MB/s，这里拆成 N 段并行拉，再按序拼接。
set -u

F="$1"
T=5027783488
URL="https://modelscope.cn/models/Qwen/Qwen3-8B-GGUF/resolve/master/Qwen3-8B-Q4_K_M.gguf"
N="${2:-8}"

P=$(stat -c %s "$F" 2>/dev/null || echo 0)
echo "已有 ${P} bytes / 目标 ${T} bytes"

if [ "$P" -eq "$T" ]; then
  echo "ALREADY_COMPLETE"
  exit 0
fi

# 清掉上一次可能残留的分片
rm -f "$F".part*

R=$((T - P))
C=$((R / N + 1))
echo "剩余 ${R} bytes，分 ${N} 段，每段约 ${C} bytes"

idx=0
for i in $(seq 0 $((N - 1))); do
  S=$((P + i * C))
  E=$((S + C - 1))
  if [ $E -ge $T ]; then E=$((T - 1)); fi
  if [ $S -ge $T ]; then break; fi
  curl -sL --retry 10 --retry-delay 2 --retry-all-errors \
       -r "${S}-${E}" -o "${F}.part${i}" "$URL" &
  idx=$((idx + 1))
done
echo "已启动 ${idx} 个并行连接"

wait

# 校验每段大小
SUM=0
OK=1
for i in $(seq 0 $((N - 1))); do
  p="${F}.part${i}"
  if [ -f "$p" ]; then
    SZ=$(stat -c %s "$p")
    echo "  part${i}: ${SZ} bytes"
    SUM=$((SUM + SZ))
  fi
done
echo "分片合计 ${SUM} bytes，期望 ${R} bytes"

if [ "$SUM" -ne "$R" ]; then
  echo "INCOMPLETE 分片不完整，保留 part 文件可重跑续传"
  exit 2
fi

# 按序追加拼接
for i in $(seq 0 $((N - 1))); do
  p="${F}.part${i}"
  if [ -f "$p" ]; then cat "$p" >> "$F"; fi
done
rm -f "$F".part*

FINAL=$(stat -c %s "$F")
echo "合并完成 ${FINAL} / ${T}"
if [ "$FINAL" -eq "$T" ]; then
  echo "SIZE_OK"
else
  echo "SIZE_MISMATCH"
  exit 3
fi
