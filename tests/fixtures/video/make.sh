#!/usr/bin/env sh
# Regenerates the video fixtures: one 64x64 frame each, Annex B elementary streams.
# Quadrant values: luma 40 on the left half, 200 on the right; Cb 90 on the top half, 160 on the
# bottom; Cr 200 on the left half, 60 on the right.
set -eu
cd "$(dirname "$0")"
pattern() {
    # X, Y, W and H are per plane, so the halves stay halves in subsampled chroma planes.
    echo "nullsrc=s=64x64:d=1:r=1,format=$1,geq=lum='if(lt(X\,W/2)\,40\,200)':cb='if(lt(Y\,H/2)\,90\,160)':cr='if(lt(X\,W/2)\,200\,60)'"
}
# HEVC Range Extensions (main444-8), as Sunshine/Apollo send for 4:4:4 streams.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$(pattern yuv444p)" -frames:v 1 \
    -c:v libx265 -pix_fmt yuv444p -profile:v main444-8 -x265-params "log-level=error:qp=4" \
    -f hevc quadrants-444.hevc
# The same at 10 bit (main444-10): every value times 4.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "nullsrc=s=64x64:d=1:r=1,format=yuv444p10le,geq=lum='if(lt(X\,W/2)\,160\,800)':cb='if(lt(Y\,H/2)\,360\,640)':cr='if(lt(X\,W/2)\,800\,240)'" \
    -frames:v 1 -c:v libx265 -pix_fmt yuv444p10le -profile:v main444-10 -x265-params "log-level=error:qp=4" \
    -f hevc quadrants-444-10.hevc
# H.264 High, 4:2:0.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$(pattern yuv420p)" -frames:v 1 \
    -c:v libx264 -pix_fmt yuv420p -profile:v high -qp 4 -x264-params log-level=error \
    -f h264 quadrants-420.h264
