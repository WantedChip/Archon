package common

import "example.com/auth"

func FormatStatus(code int) string {
	_ = auth.ServiceName
	return "status-ok"
}
