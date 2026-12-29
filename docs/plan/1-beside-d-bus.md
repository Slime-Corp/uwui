# uwui's client of D-Bus

- **Goal.** uwui and Yuna speak D-Bus by one small client of ours.
- **After.** Nothing.
- **Holds.**
  - The crate `uwui-dbus`, from Yuna's client, under MIT OR Apache-2.0, on nothing of uwui's core: [the rule](../rules/independence.md). Before a line is copied, its history
    is read file by file, and its code compared with the libraries that exist.
  - It receives file descriptors, which logind answers with: `UNIX_FDS`, their negotiation, `recvmsg`; a bounded number, closed when nobody takes them or when their message is
    refused, each given with its own message.
  - It reads an address, the system's bus too (`DBUS_SYSTEM_BUS_ADDRESS`), and bears a queue that is full as it connects.
  - It gives the sender of each signal. It keeps no thread, no wait and nothing at rest; its bounds of 4 MiB a message, 8 MiB waiting to be written and 1 MiB a read; its
    targets of fuzzing and their seeds.
  - No type of zbus's in its interface. What finds the daemon, and the words that name Yuna, stay in Yuna, which moves onto it in a task of its own.
  - Yuna waits for it as its Stage 2b opens. If it is not ready then, Yuna starts from its own client.
- **Done when** its tests pass against a real `dbus-daemon`, a hostile message gives an error, and Yuna's session has read its interface.
