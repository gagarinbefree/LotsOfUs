#!/bin/bash
# Validate fixed load runs independently of the simulator's exit code.
# Arguments are nodes, seed, loss percentage, expected copies and stdout report.
# Return success only for an isolated partition followed by full recovery.
check_report() {
    local nodes=$1 seed=$2 loss=$3 copies=$4 report=$5
    local -a lines
    mapfile -t lines <<<"$report"
    [[ ${#lines[@]} -ge 5 ]] &&
        [[ ${lines[0]} == "scenario=1 nodes=$nodes seed=$seed loss=$loss rounds=64 keep_partition=false start_utc=1727999995" ]] &&
        grep -Eq '^phase=partition missing=[1-9][0-9]* unexpected=0 leaks=0$' <<<"$report" &&
        [[ ${lines[-3]} =~ ^round=([1-9]|[1-5][0-9]|6[0-4])" copies=$copies missing=0 unexpected=0"$ ]] &&
        [[ ${lines[-2]} =~ ^virtual_ms=[0-9]+\ sent=[1-9][0-9]*\ .*\ bytes=[1-9][0-9]*$ ]] &&
        [[ ${lines[-1]} == result=converged ]]
}

# Run the fixed load matrix through run.sh's isolated Docker launcher.
# No arguments. Fail on any invalid report, failed container or inconsistent replay.
run_load() {
    local nodes copies seed loss report replay
    for nodes in 10 100 1000; do
        case "$nodes" in
            10) copies=66 ;;
            100) copies=627 ;;
            1000) copies=6250 ;;
        esac
        for seed in 7 42 2026; do
            case "$seed" in
                7) loss=0 ;;
                42) loss=20 ;;
                2026) loss=35 ;;
            esac
            report=$(run_simulation --nodes "$nodes" --seed "$seed" --loss "$loss" --rounds 64) || {
                printf '%s\n' "$report" >&2
                return 1
            }
            printf '%s\n' "$report"
            check_report "$nodes" "$seed" "$loss" "$copies" "$report" || {
                echo "Invalid load report" >&2
                return 1
            }
            if [[ $seed == 42 ]]; then
                replay=$(run_simulation --nodes "$nodes" --seed "$seed" --loss "$loss" --rounds 64) || return 1
                [[ $replay == "$report" ]] || { echo "Inconsistent replay for $nodes nodes" >&2; return 1; }
                echo "replay=matched nodes=$nodes"
            fi
        done
    done
    echo "load=passed"
}
