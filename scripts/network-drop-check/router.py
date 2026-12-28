"""The router between lumen and the Test host, for scripts/network-drop-check.sh.

Usage: router.py LUMEN_PID INTERFACE ADDRESS/PREFIX BASE_PORT

Makes a network namespace of its own beside lumen's. The caller moves INTERFACE, the far end of lumen's network
cable, into it. The Test host's ports on ADDRESS then lead to the Test host on 127.0.0.1 and to nothing else, as a
router's port forwarding does. Prints "namespace" once it has its own, and "up" once it forwards.

The sockets towards the Test host are opened by a child process that stays in the desktop's own network, and not
through pasta, lumen's way to the Test host in scripts/app-user.sh: through pasta a new UDP flow was now and then
never answered.
"""

import asyncio
import os
import socket
import subprocess
import sys

to_dialer, dialer = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)


def dial() -> None:
    """The child: opens a socket to each port of the Test host it is asked for, until the router ends."""
    while request := dialer.recv(100):
        kind, port = (int(n) for n in request.split())
        with socket.socket(socket.AF_INET, kind) as s:
            try:
                s.connect(("127.0.0.1", port))
            except OSError:
                dialer.send(b"refused")
                continue
            socket.send_fds(dialer, [b"open"], [s.fileno()])


def socket_to_host(kind: int, port: int) -> socket.socket:
    """A socket connected to the Test host's port."""
    to_dialer.send(b"%d %d" % (kind, port))
    _, fds, _, _ = socket.recv_fds(to_dialer, 100, 1)
    if not fds:
        raise ConnectionRefusedError(port)
    s = socket.socket(fileno=fds[0])
    s.setblocking(False)
    return s


async def copy(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
    try:
        while data := await reader.read(65536):
            writer.write(data)
            await writer.drain()
        writer.write_eof()
    except OSError:
        writer.close()


def tcp_forward(port: int):
    async def serve(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        try:
            host_reader, host_writer = await asyncio.open_connection(sock=socket_to_host(socket.SOCK_STREAM, port))
        except OSError:
            writer.close()
            return
        await asyncio.gather(copy(reader, host_writer), copy(host_reader, writer))
        host_writer.close()
        writer.close()

    return serve


class FromHost(asyncio.DatagramProtocol):
    def __init__(self, router: "FromLumen", client: tuple[str, int]) -> None:
        self.router, self.client = router, client

    def datagram_received(self, data: bytes, _addr: object) -> None:
        self.router.transport.sendto(data, self.client)


class FromLumen(asyncio.DatagramProtocol):
    """One forwarded UDP port. Every socket of lumen's gets a socket of its own towards the Test host."""

    def __init__(self, port: int) -> None:
        self.port = port
        self.to_host: dict[tuple[str, int], asyncio.Future[asyncio.DatagramTransport]] = {}

    def connection_made(self, transport: asyncio.DatagramTransport) -> None:
        self.transport = transport

    def datagram_received(self, data: bytes, client: tuple[str, int]) -> None:
        if client not in self.to_host:
            self.to_host[client] = asyncio.ensure_future(self.open(client))
        self.to_host[client].add_done_callback(lambda t: t.result().sendto(data))

    async def open(self, client: tuple[str, int]) -> asyncio.DatagramTransport:
        sock = socket_to_host(socket.SOCK_DGRAM, self.port)
        transport, _ = await asyncio.get_running_loop().create_datagram_endpoint(
            lambda: FromHost(self, client), sock=sock
        )
        return transport


async def main() -> None:
    interface, network, base = sys.argv[2], sys.argv[3], int(sys.argv[4])
    address = network.split("/")[0]
    async with asyncio.timeout(10):
        while interface not in [name for _, name in socket.if_nameindex()]:
            await asyncio.sleep(0.05)
    for args in (["address", "add", network, "dev", interface], ["link", "set", interface, "up"]):
        subprocess.run(["ip", *args], check=True)
    # Sunshine's ports: HTTPS, HTTP, RTSP; video, control, audio.
    servers = [await asyncio.start_server(tcp_forward(p), address, p) for p in (base - 5, base, base + 21)]
    for port in (base + 9, base + 10, base + 11):
        await asyncio.get_running_loop().create_datagram_endpoint(
            lambda port=port: FromLumen(port), local_addr=(address, port)
        )
    print("up", flush=True)
    await asyncio.gather(*(s.serve_forever() for s in servers))


if os.fork() == 0:
    to_dialer.close()
    dial()
    os._exit(0)
dialer.close()
user_ns, net_ns = (os.open(f"/proc/{sys.argv[1]}/ns/{ns}", os.O_RDONLY) for ns in ("user", "net"))
os.setns(user_ns, os.CLONE_NEWUSER)
os.setns(net_ns, os.CLONE_NEWNET)
os.unshare(os.CLONE_NEWNET)
print("namespace", flush=True)
asyncio.run(main())
