package gateway

import (
	"context"
	"fmt"
	_ "net/http/pprof"

	app "github.com/archon/service/application"
	// archon-ignore-next-line [internal-access]
	"github.com/archon/service/internal/secret"
)

type Router interface {
	Route(ctx context.Context, path string) error
}

type HttpRouter struct {
	App app.Service
}

func (r *HttpRouter) Route(ctx context.Context, path string) error {
	fmt.Println("routing", path, secret.Key)
	return r.App.Execute(ctx)
}
