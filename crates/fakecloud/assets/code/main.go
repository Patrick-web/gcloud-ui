// Command berths answers which berths are free.
package main

import (
	"encoding/json"
	"log"
	"net/http"
	"time"
)

const wait = 5 * time.Second

type Berth struct {
	Name   string  `json:"name"`
	Metres float64 `json:"metres"`
	Free   bool    `json:"free"`
}

func free(all []Berth) []Berth {
	var out []Berth
	for _, b := range all {
		if b.Free && b.Metres > 12.5 {
			out = append(out, b)
		}
	}
	return out
}

func main() {
	berths := []Berth{{"North 1", 18, true}, {"North 2", 10, true}, {"South 1", 24, false}}
	http.HandleFunc("/free", func(w http.ResponseWriter, r *http.Request) {
		if err := json.NewEncoder(w).Encode(free(berths)); err != nil {
			log.Printf("answer: %v", err)
		}
	})
	server := &http.Server{Addr: ":8080", ReadTimeout: wait}
	log.Fatal(server.ListenAndServe())
}
