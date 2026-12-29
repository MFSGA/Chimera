//! The application windows.

chimera_rpc::namespace!(expose = []);

// An inter-window message carries an arbitrary payload and belongs to the desktop shell.
chimera_rpc::resource!(event "window-message-event", targets = [desktop], capabilities(window), sensitive);
