FROM node:20-alpine AS builder
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN npm ci
COPY . .
# 测试阶段跳过登录页所用的内置账号，由 compose build args 注入
ARG VITE_DEFAULT_USERNAME=admin
ARG VITE_DEFAULT_PASSWORD=
ENV VITE_DEFAULT_USERNAME=$VITE_DEFAULT_USERNAME
ENV VITE_DEFAULT_PASSWORD=$VITE_DEFAULT_PASSWORD
RUN NODE_OPTIONS=--max-old-space-size=4096 npm run build

FROM nginx:1.27-alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=builder /app/dist /usr/share/nginx/html
EXPOSE 80
