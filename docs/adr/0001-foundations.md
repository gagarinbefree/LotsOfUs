# ADR 0001. Foundations

Accepted for development.

## Context and decision

Conversations should survive network partitions. Users choose their retention period and new peers fetch recent messages first. There is no need to order unrelated conversations globally.

Each device signs an independent journal. Replicate every journal within the selected period. Each [format 0.2](../../PROTOCOL.md) block contains one message. Verify links and detect conflicts without global consensus.

The Flutter client, console node and simulator share the Rust engine through ports and adapters. Follow the [stack](../../TECH_STACK.md) and [quality rules](../../QUALITY.md), including TDD, SOLID, Material 3 and mandatory static analysis.

## Consequences

Devices can write during partitions. Storage and bandwidth depend on total activity. Relationships between participants are public. Recovery depends on available blocks and keys. [ADR 0002](0002-recovery.md) defines recovery.
