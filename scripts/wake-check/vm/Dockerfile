# syntax=docker/dockerfile:1
#
# The computer of scripts/wake-vm-check.sh: a virtual machine whose system is the Test host's image plus a kernel,
# so that it can really sleep (suspend to RAM) and wake. Built and run by that script; needs lumen-test-host:latest.
FROM lumen-test-host:latest AS guest
USER root
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      linux-image-virtual initramfs-tools iproute2 util-linux \
 && apt-get clean
COPY --chmod=755 guest-init.sh /sbin/lumen-guest-init

FROM ubuntu:26.04
RUN apt-get update \
 && apt-get install -y --no-install-recommends qemu-system-x86 seabios ipxe-qemu e2fsprogs \
 && apt-get clean
COPY --from=guest / /guest
COPY --chmod=755 run.sh /run.sh
ENTRYPOINT ["/run.sh"]
