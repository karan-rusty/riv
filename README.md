# RIV

a small image viewer i wrote in rust completely from scratch to learn the intricacies of a image renderer.
The decoder (inflate, baseline jpeg, bmp, ppm), scaling and font are also written from scratch.

## install

linux x86_64 (glibc 2.17 or newer, wayland or x11):

```
mkdir -p ~/.local/bin && curl -fL https://github.com/karan-rusty/riv/releases/latest/download/riv-x86_64-linux.tar.gz | tar -xz -C ~/.local/bin
```

## usage
```
riv <image or folder>
riv --headless <image or folder>
```

## testing 

cargo test and cargo buiild

## known issues

- progressive jpegs and interlaced or 16 bit pngs arn't supported.
- the zone plate still shows some moire when strunk to 0.8px.
- the caption file is read again on every redraw

## Ai usages

some last commits for bug fixes and binary
and very few lines inside readme
