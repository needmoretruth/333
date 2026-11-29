# What the 333 programs run on: the site's server and observer (built in the cluster by the deploy job, on the
# builder image's Debian) and the nodes (the official release binary). Their shared libraries, curl and kubectl
# for the node update job; no program of 333 is in the image: the site's come from the releases volume, the
# nodes' from the bin volume (update.sh).
FROM docker.io/library/debian:trixie-slim
ARG KUBECTL=v1.37.2
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libsqlite3-0 libssl3t64 zlib1g \
 && rm -rf /var/lib/apt/lists/* \
 && curl -fsSLo /usr/local/bin/kubectl "https://dl.k8s.io/release/${KUBECTL}/bin/linux/amd64/kubectl" \
 && echo "$(curl -fsSL "https://dl.k8s.io/release/${KUBECTL}/bin/linux/amd64/kubectl.sha256")  /usr/local/bin/kubectl" | sha256sum -c - \
 && chmod 755 /usr/local/bin/kubectl
USER 1000
