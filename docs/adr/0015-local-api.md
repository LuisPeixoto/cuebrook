# 0015. The local API is a small server of our own, off by default

- **Date**: 2026-12-27
- **Phase**: 10
- **Status**: accepted

## Context

Other programs of the same computer want to transcribe and to read the results. A server inside an app full of private recordings is a door, and pages of the internet know how to
knock on doors of the computer where they are open.

## Decision

- **Off until a person turns it on**, and only while the app is open.
- **It listens only to 127.0.0.1.** There is no choice for another address.
- **Every request has a password** of 256 bits, made by the app and kept in the keychain. A wrong one takes a third of a second to be refused.
- **A request that comes from a browser is refused**, whatever it brings: one with `Origin` or `Sec-Fetch-Site`, or that calls this computer by another name.
- **It speaks as little HTTP as possible**: one request in each connection, JSON in and out, sizes with limits, and no pieces. What is not understood is refused.
- **It reads and starts work. It does not erase, does not change settings and does not send anything to a service.**
- **The code is ours, with some 300 lines**, over the network of the standard library.

## Not chosen

- **A server made by others**, with hyper. It brings a lot that this does not use. What is dangerous here is not HTTP: it is who can ask, and that has to be written by us in any case.
- **A socket of the system in the place of a port.** Fewer programs can talk to it, and Windows has another way.

## Consequences

- Each new route is written by hand, and has its tests.
- Any program of the same person can ask for the password in the keychain. That was already true of the library.
