# eval.sh <gguf> : scores a picker model with LocalPilot's own check
S=$(dirname "$(readlink -f "$0")"); d=$(mktemp -d); cp -r $S/kit/localpilot $S/kit/localpilot.toml $S/kit/engine $d/
mkdir -p $d/models/picker $d/localpilot-data/train; cp "$1" $d/models/picker/
echo '{"text":"zzq unique line about nothing","label":"none"}' > $d/localpilot-data/train/route.jsonl
echo '{"command":"zzq-unique-command","label":"ask"}' > $d/localpilot-data/train/risk.jsonl
cd $d && timeout 900 ./localpilot --train 2>&1 | grep -E 'right|safe|rror'; rm -rf $d
