#!/usr/bin/env sh
# Regenerates the decoded-frame fixtures for tests/decoded_frames.rs: one 80x48 frame each, Annex B
# elementary streams, losslessly coded, BT.709 limited range (flagged in the stream).
# The picture is four 40x24 blocks: red top-left, green top-right, blue bottom-left and
# (0.5, 0.25, 0.75) bottom-right. 80 is not a multiple of FFmpeg's row alignment, so the decoded
# planes come with padded strides.
set -eu
cd "$(dirname "$0")"
SRC="nullsrc=s=80x48:d=1:r=1,format=gbrp,geq=\
r='if(lt(Y\,24)\,if(lt(X\,40)\,255\,0)\,if(lt(X\,40)\,0\,128))':\
g='if(lt(Y\,24)\,if(lt(X\,40)\,0\,255)\,if(lt(X\,40)\,0\,64))':\
b='if(lt(Y\,24)\,0\,if(lt(X\,40)\,255\,191))'"
TAGS="-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv"
# H.264, 8-bit 4:2:0 (FFmpeg software decode gives yuv420p, the presenter's I420).
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$SRC" -frames:v 1 \
    -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" $TAGS \
    -c:v libx264 -qp 0 -x264-params log-level=error -f h264 blocks-420.h264
# HEVC Main 10, 10-bit 4:2:0 (software decode gives yuv420p10le, the presenter's I420P10).
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$SRC" -frames:v 1 \
    -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p10le" $TAGS \
    -c:v libx265 -profile:v main10 -x265-params "log-level=error:lossless=1" \
    -f hevc blocks-420p10.hevc
