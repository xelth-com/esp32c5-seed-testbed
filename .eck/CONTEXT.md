# Project Context: esp32c5-seed-testbed

## Overview
This repository contains the bare-metal firmware for an ESP32-C5 based Real-Time Location System (RTLS) node. The ultimate goal is to provide 3D orientation and positioning in a warehouse environment, with an immediate focus on 1D distance measurement between two nodes.

## Architecture
- **Hardware:** ESP32-C5 (Wi-Fi 6 capable, RISC-V).
- **Future Target:** esp32ee22.
- **Software Stack:** Rust `no_std` (bare-metal).
- **Key Libraries:** `esp-hal` (Hardware Abstraction Layer), `esp-radio` (Wi-Fi stack, formerly `esp-wifi`), `esp-alloc` (heap allocation).
- **Core Mechanism:** The system intends to use 802.11mc Fine Time Measurement (FTM) to calculate Time of Flight (ToF) for high-accuracy distance measurement. If hardware/crate support is insufficient, it will fallback to RSSI-based estimation.
