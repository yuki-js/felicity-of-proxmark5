# Build and test the Go host tool in a pinned Go image.
FROM golang:1.27-alpine AS build

WORKDIR /src
COPY go.mod ./
COPY . .

RUN CGO_ENABLED=0 go test ./... \
    && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/pm5ctl ./cmd/pm5ctl

FROM alpine:3.22

RUN adduser -D -H -u 10001 pm5
COPY --from=build /out/pm5ctl /usr/local/bin/pm5ctl
USER pm5

ENTRYPOINT ["pm5ctl"]
