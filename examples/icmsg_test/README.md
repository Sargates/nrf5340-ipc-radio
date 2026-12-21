# ICMsg Example
This is a simple example program to showcase the `icmsg` protocol working over
IPC. At the time of writing (initial commit), only the bonding process works;
you can't actually send data yet.

Below is an example of the ICMsg bonding process suceeding on the nRF5340 Audio
DK, which is the only board I have to test. The logging is a little messy
because I was debugging a pointer alignment panic.

## Application Core
<img src="images/app-core.png" width="600px"/>

## Network Core
<img src="images/net-core.png" width="600px"/>

