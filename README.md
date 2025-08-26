cargo +nightly component build --release

echo '{"params": {"do_token":"<access token>","name":"my-vpc","region":"nyc1"}}' \
  | wasmtime -S http ./target/wasm32-wasip1/release/create-do-vpc-wasm.wasm 
