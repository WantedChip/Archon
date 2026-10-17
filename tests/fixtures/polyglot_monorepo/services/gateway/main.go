package main

import (
	"fmt"
	"example.com/gateway/auth"
)

func main() {
	valid := auth.ValidateToken("secret")
	fmt.Printf("Token valid: %v\n", valid)
}
