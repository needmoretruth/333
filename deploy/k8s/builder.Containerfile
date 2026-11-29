# The site's deploy job (deploy.sh): the toolchain rust-toolchain.toml pins with the components it names (the pod's
# root is read-only, so rustup cannot add them at build time; a new pin there means a new tag and list here), git to
# follow main, the headers a build of n333-site may link against, and kubectl: after a switch 333-site deploy
# restarts the site Deployment through the API (crates/site/src/deploy.rs).
FROM docker.io/library/rust:1.96.0-slim-trixie
ARG KUBECTL=v1.37.2
RUN rustup component add rustfmt clippy
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates curl pkg-config libssl-dev libsqlite3-dev \
 && rm -rf /var/lib/apt/lists/* \
 && curl -fsSLo /usr/local/bin/kubectl "https://dl.k8s.io/release/${KUBECTL}/bin/linux/amd64/kubectl" \
 && echo "$(curl -fsSL "https://dl.k8s.io/release/${KUBECTL}/bin/linux/amd64/kubectl.sha256")  /usr/local/bin/kubectl" | sha256sum -c - \
 && chmod 755 /usr/local/bin/kubectl
USER 1000
