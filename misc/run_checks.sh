#!/usr/bin/env bash

cmds=(
    "python3 misc/find_unused_fluent_translations.py cedinia"
    "python3 misc/find_unused_fluent_translations.py czkawka_core"
)

failed=""
for cmd in "${cmds[@]}"; do
    out=$(eval "$cmd" 2>&1)
    if [ $? -ne 0 ]; then
        failed+="=== FAILED: $cmd ===\n$out\n\n"
    fi
done

if [ -n "$failed" ]; then
    echo -e "$failed"
    exit 1
fi

