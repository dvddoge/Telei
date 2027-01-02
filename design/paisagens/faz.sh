#!/bin/bash
# faz.sh LARGURA AMOSTRAS PARTES mundo... : malha, render e composição
cd "$(dirname "$0")"; P=D:/RustBuild/paisagens; L=$1; A=$2; Q=$3; shift 3
export TMP=$P/tmp TEMP=$P/tmp OPTIX_CACHE_PATH=$P/tmp
for m in "$@"; do
  [[ $Q == *cor* ]] && python malha.py $P $m
  "/c/Program Files/Blender Foundation/Blender 5.2/blender.exe" -b --factory-startup -P cena.py -- $P $m $L $A $Q 2>&1 | grep -E "Error|Traceback|PRONTO|line "
  python compoe.py $P $P/placas $m 2>&1 | tail -3
done
