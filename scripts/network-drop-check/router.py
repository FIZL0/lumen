"""The router between lumen and the Test host, for scripts/network-drop-check.sh.

Usage: router.py INTERFACE ADDRESS/PREFIX BASE_PORT

Starts in lumen's network namespace, where the Test host answers on 127.0.0.1, and makes a namespace of its own. The
caller moves INTERFACE, the far end of lumen's network cable, into it. The Test host's ports on ADDRESS then lead to
the Test host, as a router's port forwarding does. lumen's end of the cable can go down without this end noticing
more than silence. Prints "namespace" once it has its own, and "up" once it forwards.
"""

import asyncio
import os
import socket
import subprocess
import sys

lumen_net = os.open("/proc/self/ns/net", os.O_RDONLY)
os.unshare(os.CLONE_NEWNET)
own_net = os.open("/proc/self/ns/net", os.O_RDONLY)


def socket_to_host(kind: int, port: int) -> socket.socket:
    """A socket in lumen's namespace, connected to the Test host's port. It stays there."""
    os.setns(lumen_net, os.CLONE_NEWNET)
    try:
        s = socket.socket(socket.AF_INET, kind)
        s.connect(("127.0.0.1", port))
    finally:
        os.setns(own_net, os.CLONE_NEWNET)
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
    interface, network, base = sys.argv[1], sys.argv[2], int(sys.argv[3])
    address = network.split("/")[0]
    print("namespace", flush=True)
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


asyncio.run(main())
