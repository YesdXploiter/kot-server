# How the game connects

## What the game does

1. It asks its balancer, `https://balancer.kingofthieves.com/appserver`, over HTTPS. The answer is a line of XML: the address and the port of the game server, or a notice about maintenance.
2. It connects to that address over TLS 1.2. The certificate of the server is compared with the one stored inside the game's library. The name in the certificate is not checked.

So there are two obstacles for your own server: the address and the certificate.

## Why redirecting the address alone is not enough

A router, a name server or a `hosts` file can lead `balancer.kingofthieves.com` to your computer. But:

- the first request goes over HTTPS, and only the owners of the domain can get a certificate for it. Android does not trust certificates added by the user in this app;
- the second connection accepts nothing but the certificate stored in the library. Only the game's owners have the key to it.

That is why **the copy from the store can't play on a private server by redirection alone**, whatever the router does. In principle both can be got around on a rooted phone (a system certificate for the first, replacing the certificate in the memory of the
running game for the second), but this project has no tool for that, and nobody has tried it.

What can be done is to leave the game's **code** alone and change only two pieces of **data** in the library: the address and the certificate. The patcher does exactly that with `--stock`.

## Kinds of copies

| Patcher | What changes in the game | Where it connects |
|---|---|---|
| `--server 192.168.1.10` | address, certificate, small fixes of the code | to this address |
| `--server 192.168.1.10 --stock` | address and certificate | to this address |
| `--routed` | certificate, `https` to `http` in the address, small fixes | to its own `balancer.kingofthieves.com`: you lead it to the server |
| `--routed --stock` | certificate, `https` to `http` in the address | the same |

With `--routed` the copy knows nothing about your network. When the address of the server changes, only the record in the router does, and the same copy works at home, at a friend's place and anywhere else where the name leads to a server with the same certificate.

## Redirecting the address

Start the server with `--routed`: it also answers on port 80, where the game's own address leads. Then choose one of the ways. `192.168.1.10` stands for the computer with the server.

**The server itself as a name server.** The easiest way when the router can't do it:

    kot --dns 192.168.1.1

`192.168.1.1` is the real name server, usually the router. The server answers the question about the game itself and passes all the others on. In the Wi-Fi settings of the phone choose a static address and write the address of the computer as DNS 1. Leave DNS 2 empty.
It answers only addresses of home networks, and takes the port only at the address of the computer in this network, so it gets along with the name service of Windows or Linux itself.

**dnsmasq, OpenWrt** (`/etc/dnsmasq.conf`):

    address=/balancer.kingofthieves.com/192.168.1.10

**Pi-hole:** Local DNS, DNS Records. **AdGuard Home:** Filters, DNS rewrites. **Keenetic** (command line): `ip host balancer.kingofthieves.com 192.168.1.10`. **MikroTik:** `/ip dns static add name=balancer.kingofthieves.com address=192.168.1.10`.

**A rooted phone:** a line in `/system/etc/hosts`:

    192.168.1.10 balancer.kingofthieves.com

If nothing changes:

- turn off "Private DNS" in the network settings of Android: with it the phone does not ask your router;
- check in a browser on the phone: `http://balancer.kingofthieves.com/stock` must show a line with the address of your computer and port 8380. If it does not, the name still leads elsewhere, or a firewall closes port 80;
- on Linux ports 80 and 53 need a permission: `sudo setcap cap_net_bind_service=+ep target/release/kot`.

## Ports

| Port | What for | Who needs it |
|---|---|---|
| 8377 | balancer, pictures of news and festivals (HTTP) | every phone |
| 80 | the same, with `--routed` or `--dns` | routed copies |
| 8378 | game (TLS) | copies with the fixes |
| 8380 | game (TLS) | `--stock` copies |
| 53, UDP | names, with `--dns` | phones that use it |
| 8379 | control panel | only this computer, it is never opened to the network |

## What a copy with the game's own code lacks

The server knows such a copy by the port: the copy asks the balancer for `/stock` and is sent to port 8380. The server does not offer it what would crash the game or lead to a purchase for real money.

| | With the fixes | `--stock` |
|---|---|---|
| Architect and Lock Breaker Cards | sold for orbs | not offered. If the owner of the server gives them, they work |
| Dungeon skins that have an upgraded door | sold for orbs | only as a gift: the game crashes after buying one without the door |
| Bazaar | open | closed: the game opens it only with ads |
| Not enough orbs | the shop opens, or a line says so | an empty window |
| Door of a dungeon skin | stays | looks ordinary after collecting skulls, until the next login |
| Badge on Contracts when no reward is waiting | none | "!" |

The fixes are in `patcher/fixes/client.s`, with a comment on each. They fit only the arm64-v8a library of 2.85. `--stock` does not depend on that: it looks for the address and the certificate wherever they are.
