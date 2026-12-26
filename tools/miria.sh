#!/bin/sh
# The programs Miria thinks and listens with: llama.cpp and whisper.cpp (MIT),
# static, each in three makes: v2 for every computer since about 2009, v3 with
# AVX2, v4 with AVX-512. The system takes the quickest one that fits
# (sysboard/src/models.rs). Needs zig, cmake and ninja; the results are in
# build/miria/{v2,v3,v4}.
set -e
cd "$(dirname "$0")/.."; here=$PWD; to=$here/build/miria; w=$to/work; mkdir -p "$w"
get() { # name address sum
  [ -d "$w/$1" ] && return
  curl -fsSL -o "$w/$1.tgz" "$2"; [ "$(shasum -a 256 "$w/$1.tgz" | cut -c1-64)" = "$3" ] || { echo "$1 is not what it should be"; exit 1; }
  mkdir "$w/$1"; tar xzf "$w/$1.tgz" -C "$w/$1" --strip-components 1; rm "$w/$1.tgz"
}
get llama https://github.com/ggml-org/llama.cpp/archive/refs/tags/v1.2.0.tar.gz 37b7738ab4410424bc0534720c39b9cfd0157f2ee99f971b2428f512c386f895
get whisper https://github.com/ggml-org/whisper.cpp/archive/refs/tags/v1.9.6.tar.gz 7ab15dc88022d2425ad94dcffd8abbf1b6d7018089b4e48d6b40780738e0b445
for t in cc c++ ar ranlib; do case $t in c*) a="-target x86_64-linux-musl";; *) a="";; esac; printf '#!/bin/sh\nexec zig %s %s "$@"\n' "$t" "$a" > "$w/z$t"; chmod +x "$w/z$t"; done
make() { # source program level
  case $3 in
    v2) m=x86_64_v2; f="-DGGML_AVX=OFF -DGGML_AVX2=OFF -DGGML_FMA=OFF -DGGML_F16C=OFF -DGGML_BMI2=OFF";;
    v3) m=x86_64_v3; f="-DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON";;
    v4) m=x86_64_v4+avx512vbmi+avx512vnni; f="-DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON -DGGML_AVX512=ON -DGGML_AVX512_VBMI=ON -DGGML_AVX512_VNNI=ON";;
  esac
  cmake -S "$w/$1" -B "$w/$1-$3" -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
    -DCMAKE_C_COMPILER="$w/zcc" -DCMAKE_CXX_COMPILER="$w/zc++" -DCMAKE_AR="$w/zar" -DCMAKE_RANLIB="$w/zranlib" \
    -DCMAKE_C_FLAGS="-mcpu=$m" -DCMAKE_CXX_FLAGS="-mcpu=$m" -DCMAKE_EXE_LINKER_FLAGS="-static -s" -DBUILD_SHARED_LIBS=OFF \
    -DGGML_STATIC=ON -DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_OPENMP=OFF -DGGML_ACCELERATE=OFF -DGGML_BLAS=OFF -DGGML_METAL=OFF \
    -DLLAMA_OPENSSL=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_APP=OFF \
    -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF $f > "$w/$1-$3.log" 2>&1
  ninja -C "$w/$1-$3" "$2" >> "$w/$1-$3.log" 2>&1 || { tail -20 "$w/$1-$3.log"; exit 1; }
  mkdir -p "$to/$3"; cp "$w/$1-$3/bin/$2" "$to/$3/$2"; ls -la "$to/$3/$2"
}
for l in ${*:-v2 v3 v4}; do make llama llama-server "$l"; make whisper whisper-cli "$l"; done
