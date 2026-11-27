#!/usr/bin/env bash
# Start the keeper detached, holding a sleep inhibitor so the machine does not
# auto-suspend while it runs (closing the lid can still suspend it).
# Output goes to engine/keeper.log.
cd "$(dirname "$0")"
# Anchored so it matches the python process, not a shell whose command line mentions it.
if pgrep -f '^/\S*/\.venv/bin/python -m probity_engine\.keeper' > /dev/null; then
  echo "keeper already running"; exit 0
fi
setsid nohup systemd-inhibit --what=sleep:idle --who=probity-keeper \
  --why="Settling and publishing hourly forecasts" --mode=block \
  env PYTHONUNBUFFERED=1 uv run python -m probity_engine.keeper >> keeper.log 2>&1 < /dev/null &
echo "keeper started; log: engine/keeper.log"
