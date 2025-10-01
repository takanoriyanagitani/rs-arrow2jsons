#!/bin/sh

export ENV_PARENT_DIR=./sample.d
export ENV_DAT_EXT=dat

geninput(){
	echo generating input files...

	mkdir -p sample.d

	printf '4200000000000000''4300000000000000' | xxd -r -ps > ./sample.d/timestamp.dat
	printf '01000000''02000000' | xxd -r -ps > ./sample.d/status.dat
	printf '0000803f''00000040' | xxd -r -ps > ./sample.d/value.dat
}

geninput

./raw2arrow2jsonl | jq -c
