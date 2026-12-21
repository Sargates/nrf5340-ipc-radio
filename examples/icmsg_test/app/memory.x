/* src: https://github.com/0e4ef622/icmsg-rs/blob/master/examples/trouble-sdc-nrf5340/net-core/memory.x */
MEMORY
{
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
ERROR: the ICMSG_TX_APP and ICMSG_TX_NET regions are overlapping");

