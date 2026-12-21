Even though this crate is named "ICMsg"--and even though Zephyr's protocol (and
set up and terminology) were referenced/used for this implementation--this is
not (or intended to be) compatible with Zephyr's ICMsg protocol. I stole the
name "ICMsg" because I needed to implement IPC in Rust and this is literally an
"inter-core messaging" protocol. If you need Zephyr-compatibility, see [this
way better crate](https://github.com/0e4ef622/icmsg-rs) which I also used as a
reference for this implementation.

## Using This Crate

To use this crate, you need a linker script that defines the following labels:
- `__ipc_app_write_start`
- `__ipc_app_write_end`
- `__ipc_net_write_start`
- `__ipc_net_write_end`

An example script would look like this:
```linkerscript
/* FYI: This script relies on `link.x` from the `cortex-rt` crate to place the
   stack, readonly data, and load writable data into RAM from FLASH. */
/* src: https://github.com/0e4ef622/icmsg-rs/blob/master/examples/trouble-sdc-nrf5340/net-core/memory.x */
MEMORY
{
  /* These FLASH and RAM regions are for the application core, they will not work for the network core. */
  FLASH : ORIGIN = 0x00000000, LENGTH = 1024K
  RAM : ORIGIN = 0x20000000, LENGTH = 256K
  /* The TX of one core is the RX of the other one */
  ICMSG_TX_APP : ORIGIN = 0x20070000, LENGTH = 0x0800
  ICMSG_TX_NET : ORIGIN = 0x20078000, LENGTH = 0x0800
}

__ipc_app_write_start = ORIGIN(ICMSG_TX_APP);
__ipc_app_write_end   = ORIGIN(ICMSG_TX_APP) + LENGTH(ICMSG_TX_APP);
__ipc_net_write_start = ORIGIN(ICMSG_TX_NET);
__ipc_net_write_end   = ORIGIN(ICMSG_TX_NET) + LENGTH(ICMSG_TX_NET);

ASSERT(ORIGIN(RAM) + LENGTH(RAM) <= ORIGIN(ICMSG_TX_APP), "
ERROR: the RAM and ICMSG_TX_APP regions are overlapping");
ASSERT(ORIGIN(ICMSG_TX_APP) + LENGTH(ICMSG_TX_APP) <= ORIGIN(ICMSG_TX_NET), "
ERROR: the ICMSG_TX_NET and ICMSG_TX_APP regions are overlapping");

```

