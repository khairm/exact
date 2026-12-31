package android.view;

import android.content.Context;
import android.content.res.AssetManager;
import android.content.res.Resources;

public class ContextThemeWrapper extends Context {
    private final Context base;
    public int themeForTest;

    public ContextThemeWrapper(Context base, int theme) {
        this.base = base;
        themeForTest = theme;
    }
    public void setTheme(int theme) { themeForTest = theme; }
    @Override public Resources getResources() { return base.getResources(); }
    @Override public AssetManager getAssets() { return base.getAssets(); }
    @Override public Object getSystemService(String name) { return base.getSystemService(name); }
    @Override public <T> T getSystemService(Class<T> service) { return base.getSystemService(service); }
}
