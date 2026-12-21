
CRESET := \e[m
CFORERED := \e[31m
CFOREGRN := \e[32m
CFOREYLW := \e[33m
CFOREBLU := \e[36m

APP_ARCH := thumbv8m.main-none-eabihf
NET_ARCH := thumbv8m.main-none-eabi

APP_ARTIFACT_DIR := target/$(APP_ARCH)/debug
NET_ARTIFACT_DIR := target/$(NET_ARCH)/debug
# shitty fix: separate variable because we can't `cd` for the final build step with `mergehex`
#* coming back to this, it probably would have been simpler to just make a
#* dedicated `build` directory next to the Makefile.
#* Whatever, I wrote this two months ago
APP_ARTIFACT_DIR_FULL := app/$(APP_ARTIFACT_DIR)
NET_ARTIFACT_DIR_FULL := net/$(NET_ARTIFACT_DIR)
APP_TARGET := nrf53-app
NET_TARGET := nrf53-net

APP_INTERMEDIATE := app.hex
NET_INTERMEDIATE := net.hex

# Include a `.env` file next to the `app/` and `net/` directories and the
# `Makefile` symlink that contains this definition.
# ```
# # Not bash syntax
# JTAG_PROBE := XXXX:XXXX:XXXXXXXXXXXX
# ```
# The number is going to be different for every board (maybe every host computer?
# not sure), but it's whatever JTAG serial number pops up when trying to attach
# with `probe-rs attach /path/to/elf` manually, or any other method of enumerating
# embedded debug interfaces
# 
# src: https://stackoverflow.com/a/70663753/21809212
ifneq (,$(wildcard ./.env))
    include .env
    export
endif
JTAG_PROBE ?= YOUR JTAG PROBE

all: build copy-merge recover flash

recover: build
	@printf "$(CFOREYLW) ******************* Wiping MCU ******************* $(CRESET)\n"
	@# wiping both cores beforehand is required in most cases.
	@# `probe-rs` fails to attach to the application core if the network core is
	@# "locked". I think the issue occurs if the network core has already been
	@# flashed, but specific registers haven't been set to allow for the network
	@# core to be inspected by the debugger (maybe `APPROTECT`?)
	@# Wiping both explcitly prevents that.
	@printf ">>> "
	nrfjprog -f NRF53 --recover --coprocessor CP_APPLICATION
	@printf ">>> "
	nrfjprog -f NRF53 --recover --coprocessor CP_NETWORK

build:
	@printf "$(CFOREYLW) ******************* Building cargo project ******************* $(CRESET)\n"
	@# Build the sub-crates
	@printf ">>> "
	@# `cd` is necessary because we removed the Cargo workspace. rust-analyzer
	@# doesn't work well with different targets in one workspace
	cd app && cargo build -p nrf53-app --target $(APP_ARCH)
	@printf ">>> "
	cd net && cargo build -p nrf53-net --target $(NET_ARCH)

copy-merge:
	@printf "$(CFOREYLW) ******************* Converting \`elf\` to \`hex\` ******************* $(CRESET)\n"
	@# objcopy both ELF files
	@printf ">>> "
	cd app && cargo objcopy -p $(APP_TARGET) --target $(APP_ARCH) -- -O ihex $(APP_ARTIFACT_DIR)/$(APP_INTERMEDIATE)
	@printf ">>> "
	cd net && cargo objcopy -p $(NET_TARGET) --target $(NET_ARCH) -- -O ihex $(NET_ARTIFACT_DIR)/$(NET_INTERMEDIATE)

	@# call nordic's `mergehex` to merge the two hex files and enable flashing both
	@# core's programs concurrently
	@printf ">>> "
	mergehex -m $(APP_ARTIFACT_DIR_FULL)/$(APP_INTERMEDIATE) $(NET_ARTIFACT_DIR_FULL)/$(NET_INTERMEDIATE) -o $(APP_ARTIFACT_DIR_FULL)/merged.hex

flash:
	@printf "$(CFOREYLW) ******************* Flashing MCU ******************* $(CRESET)\n"
	@# flash the microcontroller
	@printf ">>> "
	nrfjprog --program $(APP_ARTIFACT_DIR_FULL)/merged.hex --recover --verify --reset
	@printf "$(CFOREGRN) ******************* Successfully flashed nRF5340 ******************* $(CRESET)\n"

clean:
	@printf "$(CFOREYLW) ******************* Cleaning cargo project ******************* $(CRESET)\n"
	@printf ">>> "
	cd app && cargo clean
	cd net && cargo clean

attach-app:
	@printf "$(CFOREYLW) ******************* Attaching Application Core ******************* $(CRESET)\n"
	@printf ">>> "
	cd app && probe-rs attach --chip nRF5340_xxAA --probe $(JTAG_PROBE) ./target/$(APP_ARCH)/debug/nrf53-app

attach-net:
	@printf "$(CFOREYLW) ******************* Attaching Network Core ******************* $(CRESET)\n"
	@printf ">>> "
	cd net && probe-rs attach --chip nRF5340_xxAA --probe $(JTAG_PROBE) ./target/$(NET_ARCH)/debug/nrf53-net
