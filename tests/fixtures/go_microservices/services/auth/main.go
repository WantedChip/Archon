package auth

import "example.com/billing/internal"

const ServiceName = "auth-service"

func ProcessAuth() string {
	return internal.DirectCharge()
}
