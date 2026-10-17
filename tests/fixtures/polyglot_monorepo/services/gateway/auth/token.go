package auth

import "example.com/gateway/handlers"

type TokenValidator struct {
	Fallback handlers.HealthResponse
}

func ValidateToken(token string) bool {
	return token != ""
}
