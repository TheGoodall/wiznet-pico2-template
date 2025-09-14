target := 'thumbv8m.main-none-eabihf'
build:
	cargo build --target {{target}} --release

run: build
	sudo picotool load -x -t elf  target/{{target}}/release/wiznet-pico2-template
load: build
	sudo picotool load -t elf  target/{{target}}/release/wiznet-pico2-template
clippy:
	cargo clippy --target {{target}}
