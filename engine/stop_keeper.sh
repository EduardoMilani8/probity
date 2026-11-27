#!/usr/bin/env bash
# Stop the keeper (its sleep inhibitor goes away with it).
pkill -f '^/\S*/\.venv/bin/python -m probity_engine\.keeper' && echo "keeper stopped" || echo "keeper not running"
