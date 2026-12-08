// 登录门：没登录只显示“设置口令”或“登录”表单；登录后才显示子内容（桌面）。
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { AuthError, getStatus, login, logout, setupPassphrase, type AuthStatus } from "./authApi";

/** 口令表单：首次设置与登录共用一个样子，只是文字和调用的接口不同。 */
function PassphraseForm(props: {
  mode: "setup" | "login";
  onDone: (s: AuthStatus) => void;
}) {
  const [passphrase, setPassphrase] = useState("");
  const [error, setError] = useState<string | null>(null);
  const isSetup = props.mode === "setup";

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      props.onDone(await (isSetup ? setupPassphrase : login)(passphrase));
      setPassphrase(""); // 用完立刻清掉，不在页面状态里久留
    } catch (err) {
      setError(err instanceof AuthError ? `${err.code}：${err.message}` : String(err));
    }
  }

  return (
    <form onSubmit={submit} data-testid={isSetup ? "setup-form" : "login-form"}>
      <h2>{isSetup ? "首次使用：设置口令" : "请输入口令"}</h2>
      {isSetup && <p>口令至少 8 个字符。设置后只能用它登录，请自己记好。</p>}
      <input
        type="password"
        aria-label="口令"
        autoComplete={isSetup ? "new-password" : "current-password"}
        value={passphrase}
        onChange={(e) => setPassphrase(e.target.value)}
      />
      <button type="submit">{isSetup ? "设置并进入" : "登录"}</button>
      {error && <p data-testid="auth-error">{error}</p>}
    </form>
  );
}

export function AuthGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<AuthStatus | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    getStatus()
      .then(setStatus)
      .catch((e: unknown) => setLoadError(String(e)));
  }, []);

  if (loadError) return <p data-testid="auth-load-error">无法获取登录状态：{loadError}</p>;
  if (!status) return <p>加载中…</p>;
  if (!status.authenticated) {
    return (
      <PassphraseForm
        mode={status.configured ? "login" : "setup"}
        onDone={(s) => setStatus({ configured: true, authenticated: s.authenticated })}
      />
    );
  }
  return (
    <section data-testid="desktop">
      <button
        onClick={async () => {
          await logout();
          setStatus({ configured: true, authenticated: false });
        }}
      >
        退出登录
      </button>
      {children}
    </section>
  );
}
