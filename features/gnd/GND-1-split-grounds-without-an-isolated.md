---
id: GND-1
title: Split grounds without an isolated circuit
status: done
summary: Split grounds without an isolated circuit, except a single regulator's local ground.
code:
  - erc_checks/src/gnd/gnd_1.rs
---

The exception needs one regulator, only its own parts on the ground, and a single joint to its power ground.
