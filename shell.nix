{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  buildInputs = with pkgs; [
    # Rust toolchain
    rustc
    cargo
    clippy
    rustfmt

    # For git2-rs (libgit2 bindings)
    pkg-config
    openssl
    libgit2
    zlib

    # Development tools
    git
  ];

  shellHook = ''
    echo ""
    echo "git-agent Development Environment"
    echo "=================================="
    echo "Rust: $(rustc --version)"
    echo "Cargo: $(cargo --version)"
    echo ""
    echo "Commands:"
    echo "  cargo build          - Build the project"
    echo "  cargo run -- init    - Run with init command"
    echo "  cargo test           - Run tests"
    echo "  cargo clippy         - Lint"
    echo ""
  '';

  # Required for git2-rs to find libgit2
  LIBGIT2_SYS_USE_PKG_CONFIG = "1";
}
