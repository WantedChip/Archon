package handlers

type HealthResponse struct {
	Status string
}

func GetHealth() HealthResponse {
	return HealthResponse{Status: "ok"}
}
